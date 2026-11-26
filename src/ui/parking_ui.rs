//! Bounded post-move verification for regular managed parking actions.
use super::*;
impl App {
    /// Leave the workspace intact while parking its currently shown managed sources.
    pub(super) unsafe fn park_desktop_workspace(&mut self) -> Result<(), String> {
        self.cancel_peek();
        self.cancel_group_drag();
        if let Some(overview) = &self.overview {
            overview.hide();
        }
        self.capture_app_layouts()?;
        let previous_group = self.active_custom;
        let previous_app = self.active_app.clone();
        if let Err(error) = self.activate_stage(&[], None, None) {
            self.active_custom = previous_group.filter(|id| self.custom_groups.group(*id).is_ok());
            self.active_app = previous_app;
            return Err(error);
        }
        self.active_app = None;
        self.save_preferences();
        Ok(())
    }

    pub(super) unsafe fn queue_parking_check(
        &mut self,
        handle: u64,
        target: crate::parking::Target,
    ) {
        self.parking_checks
            .insert(handle, PendingParking::verifying(target));
        SetTimer(self.window, 3, 100, None);
    }
    pub(super) unsafe fn verify_parked_sources(&mut self) {
        if !self.session.healthy() {
            self.parking_checks.clear();
            return;
        }
        let mut changed = false;
        let checks = std::mem::take(&mut self.parking_checks);
        for (handle, mut pending) in checks {
            if !self
                .previews
                .iter()
                .any(|p| p.source.handle == handle && !p.presented && p.parking.is_none())
            {
                continue;
            }
            let result = (|| -> Result<bool, String> {
                self.session.managed(handle)?;
                let (normal, clear, bounds) =
                    platform::parking_observation(platform::hwnd(handle), pending.target)?;
                match pending
                    .progress
                    .poll(pending.started.elapsed(), normal, clear, bounds)
                {
                    crate::parking::Step::Attach => {
                        changed = true;
                        if let Some(p) =
                            self.previews.iter_mut().find(|p| p.source.handle == handle)
                        {
                            p.state = "Parked".into();
                        }
                        Ok(true)
                    }
                    crate::parking::Step::Correct => {
                        self.session.correct_parking(
                            handle,
                            pending.target.ok_or("Missing parking target")?,
                        )?;
                        Ok(false)
                    }
                    crate::parking::Step::Timeout => Err(
                        "Window did not settle beyond the parking clearance within 3 seconds"
                            .into(),
                    ),
                    _ => Ok(false),
                }
            })();
            match result {
                Ok(false) => {
                    self.parking_checks.insert(handle, pending);
                }
                Ok(true) => {}
                Err(error) => {
                    changed = true;
                    let latest = self
                        .previews
                        .iter()
                        .find(|p| p.source.handle == handle)
                        .and_then(|p| p.latest_placement.clone());
                    let restored = self.session.show(handle, latest.as_ref());
                    if let Some(p) = self.previews.iter_mut().find(|p| p.source.handle == handle) {
                        p.presented = restored.is_ok();
                        p.state = if restored.is_ok() {
                            "Shown (parking failed)"
                        } else {
                            "Recovery needed"
                        }
                        .into();
                    }
                    self.notice = match restored {
                        Ok(()) => format!("Parking stopped; window restored: {error}"),
                        Err(e) => format!("Parking stopped: {error}; {e}"),
                    };
                }
            }
        }
        if changed {
            self.layout();
        }
    }
}
