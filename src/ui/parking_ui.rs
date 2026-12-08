//! Bounded post-move verification for regular managed parking actions.
use super::*;
impl App {
    /// Keep management records and the recovery journal when any restoration fails.
    pub(super) unsafe fn restore_all_and_stop(&mut self) -> Result<(), String> {
        self.cancel_peek();
        self.pause_enrollment();
        // Explicit Stop must not leave a delayed initial-park action armed.
        for p in &mut self.previews {
            p.parking = None;
        }
        self.finish_all()?;
        self.active = None;
        self.previews.clear();
        self.groups.clear();
        if let Some(w) = &self.overview {
            w.hide();
        }
        self.app_focus.clear();
        self.foreground_history.clear();
        self.minimize_handoff.clear();
        self.active_app = None;
        self.active_group = None;
        self.selected = 0;
        self.scroll = 0;
        self.dock.take();
        Ok(())
    }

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
        let shown_apps = self
            .previews
            .iter()
            .filter(|p| p.presented)
            .map(|p| p.chrome.app_key.as_str())
            .collect::<std::collections::HashSet<_>>();
        let label = previous_group
            .and_then(|id| self.custom_groups.group(id).ok().map(|g| g.name.clone()))
            .or_else(|| {
                if shown_apps.len() == 1 {
                    self.previews
                        .iter()
                        .find(|p| p.presented)
                        .map(|p| p.chrome.app_name.clone())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| "previous workspace".into());
        let bookmark = crate::desktop_view::Bookmark {
            group: previous_group,
            windows: self
                .previews
                .iter()
                .filter(|p| p.presented)
                .map(|p| (p.source.handle, p.chrome.token))
                .collect(),
            focus: self.active,
            label,
        };
        if let Err(error) = self.activate_stage(&[], None, None) {
            self.active_custom = previous_group.filter(|id| self.custom_groups.group(*id).is_ok());
            self.active_app = previous_app;
            return Err(error);
        }
        self.active_app = None;
        self.desktop_return = Some(bookmark);
        self.save_preferences();
        Ok(())
    }

    fn desktop_is_parked(&self) -> bool {
        self.active_custom.is_none() && !self.previews.iter().any(|p| p.presented)
    }
    fn resolve_desktop_return(
        &self,
        verify_lifetimes: bool,
    ) -> Result<crate::desktop_view::Return, String> {
        let bookmark = self
            .desktop_return
            .as_ref()
            .ok_or("No previous workspace to return to")?;
        bookmark.resolve(
            &self
                .custom_groups
                .groups
                .iter()
                .map(|g| g.id)
                .collect::<Vec<_>>(),
            &self
                .previews
                .iter()
                .filter(|p| {
                    !verify_lifetimes || p.identity.as_ref().is_some_and(platform::same_window)
                })
                .map(|p| (p.source.handle, p.chrome.token))
                .collect::<Vec<_>>(),
        )
    }
    pub(super) fn desktop_action(&self) -> (bool, String) {
        if self.desktop_is_parked() {
            if let Some(bookmark) = self
                .desktop_return
                .as_ref()
                .filter(|_| self.resolve_desktop_return(false).is_ok())
            {
                let label = bookmark
                    .group
                    .and_then(|id| self.custom_groups.group(id).ok().map(|g| g.name.clone()))
                    .unwrap_or_else(|| bookmark.label.clone());
                return (self.hotkey, format!("Return to {label}"));
            }
            return (false, "Show desktop".into());
        }
        (self.hotkey, "Show desktop".into())
    }
    pub(super) unsafe fn toggle_desktop_view(&mut self) -> Result<(), String> {
        if self.desktop_is_parked() && self.desktop_return.is_some() {
            match self.resolve_desktop_return(true)? {
                crate::desktop_view::Return::Group(id) => {
                    let focus = self
                        .desktop_return
                        .as_ref()
                        .and_then(|bookmark| bookmark.focus);
                    self.open_custom(id, focus)?;
                }
                crate::desktop_view::Return::Windows { targets, focus } => {
                    self.activate_stage(&targets, focus, None)?;
                    self.active_app = focus.and_then(|id| {
                        self.previews
                            .iter()
                            .find(|p| p.source.handle == id)
                            .map(|p| p.chrome.app_key.clone())
                    });
                    if let Some(key) = &self.active_app {
                        self.foreground_history.used(key);
                    }
                }
            }
            self.desktop_return = None;
            Ok(())
        } else {
            self.park_desktop_workspace()
        }
    }
    pub(super) unsafe fn layout_view_desktop(&self, viewport: [i32; 4]) {
        if let Some(button) = &self.view_desktop_button {
            let (enabled, label) = self.desktop_action();
            button.label(&label);
            button.hint(if enabled {
                &label
            } else {
                "No shown managed windows or previous workspace available"
            });
            EnableWindow(button.handle, i32::from(enabled));
            if self.desktop_is_parked() && enabled {
                SetPropW(
                    button.handle,
                    windows_sys::core::w!("StageManager.DesktopReturn"),
                    1usize as HANDLE,
                );
            } else {
                RemovePropW(
                    button.handle,
                    windows_sys::core::w!("StageManager.DesktopReturn"),
                );
            }
            let width = (viewport[2] as f64 / self.scale).round() as i32;
            button.layout(
                crate::sidebar_layout::view_desktop_layout(self.sidebar_mode, width)
                    .map(|n| self.px(n)),
                [0, 0, viewport[2], self.px(self.sidebar_metrics().header)],
            );
        }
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
                    .poll(pending.deadline.elapsed(), normal, clear, bounds)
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
