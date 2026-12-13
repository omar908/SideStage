//! Native foreground reconciliation, sharing enrollment and app activation actions.
use super::*;
pub(super) const TIMER: usize = 8;
pub(super) unsafe fn input_time() -> Option<u32> {
    let mut input = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    (GetLastInputInfo(&mut input) != 0).then_some(input.dwTime)
}
impl App {
    pub(super) unsafe fn cancel_foreground_retry(&mut self) {
        self.focus_readiness = None;
        KillTimer(self.window, TIMER);
    }
    pub(super) unsafe fn queue_foreground(&mut self, handle: u64, at: u32) {
        self.cancel_foreground_retry();
        if self.follow_foreground(handle, at) {
            self.focus_readiness =
                Some(if self.previews.iter().any(|p| p.source.handle == handle) {
                    crate::focus_flow::Readiness::managed(handle, at)
                } else {
                    crate::focus_flow::Readiness::new(handle, at)
                });
            SetTimer(self.window, TIMER, 100, None);
        }
    }
    pub(super) unsafe fn retry_foreground(&mut self) {
        let Some(mut pending) = self.focus_readiness.take() else {
            KillTimer(self.window, TIMER);
            return;
        };
        let accepting = self.tracking.accepts(pending.timestamp())
            && self.fullscreen_pause.accepts(pending.timestamp());
        if let Some((handle, at)) = pending.next(GetForegroundWindow() as u64, accepting) {
            if self.follow_foreground(handle, at) {
                self.focus_readiness = Some(pending);
                return;
            }
        }
        KillTimer(self.window, TIMER);
    }
    unsafe fn follow_foreground(&mut self, handle: u64, at: u32) -> bool {
        use crate::focus_flow::{Action, Context};
        let input_at = input_time();
        if self.minimize_handoff.blocks(at, input_at) {
            return false;
        }
        let h = platform::hwnd(handle);
        if self.user_excluded(handle) {
            return false;
        }
        let candidate = self.allowed_candidate(h);
        let managed = self.previews.iter().find(|p| p.source.handle == handle);
        let action = crate::focus_flow::decide(Context {
            tracking: self.tracking.accepts(at) && self.fullscreen_pause.accepts(at),
            current: GetForegroundWindow() == h,
            eligible: candidate.is_some(),
            minimized: IsIconic(h) != 0,
            managed: managed.is_some(),
            parking: managed.is_some_and(|p| p.parking.is_some())
                || self.parking_checks.contains_key(&handle),
            pending_minimize: self.pending_minimize.iter().any(|p| p.0 == handle),
        });
        if action == Action::WaitForEligibility {
            return true;
        }
        if action == Action::Ignore {
            return false;
        }
        if !self.session.healthy() {
            self.block_tracking();
            return false;
        }
        let result = match action {
            Action::EnrollVisible => self
                .enroll_source(candidate.unwrap(), crate::enrollment::Intent::Focus)
                .and_then(|()| {
                    self.active = Some(handle);
                    self.capture_app_window(handle)?;
                    self.save_preferences();
                    Ok(())
                }),
            Action::ReconcileManaged => {
                let p = self
                    .previews
                    .iter()
                    .find(|p| p.source.handle == handle)
                    .unwrap();
                let key = p.chrome.app_key.clone();
                let identity = p.identity.as_ref();
                let mut containing = vec![crate::app_identity::key(&key)];
                for group in &self.custom_groups.groups {
                    if group.contains_window(&key, identity, |e| {
                        identity.is_some_and(platform::same_window) && custom_ui::marker_matches(e)
                    }) {
                        containing.push(crate::custom_groups::key(group.id));
                    }
                }
                let active = self
                    .active_custom
                    .map(crate::custom_groups::key)
                    .or_else(|| self.active_app.clone());
                let destination =
                    self.foreground_history
                        .destination(active.as_deref(), &key, |group| {
                            containing
                                .iter()
                                .any(|key| crate::app_identity::same(key, group))
                        });
                if p.presented
                    && active
                        .as_ref()
                        .is_some_and(|key| crate::app_identity::same(key, &destination))
                {
                    self.active = Some(handle);
                    return false;
                }
                // Reuse stage activation, never the sidebar gesture that adds membership.
                self.activate_app(&destination, Some(handle))
            }
            Action::Ignore | Action::WaitForEligibility => unreachable!(),
        };
        if let Err(error) = result {
            self.notice = format!("Foreground tracking: {error}");
        }
        self.layout();
        false
    }
}
