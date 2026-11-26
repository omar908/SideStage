//! Native foreground reconciliation, sharing enrollment and app activation actions.
use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Enrollment {
    Park,
    Minimized,
    Visible,
}
impl App {
    pub(super) unsafe fn follow_foreground(&mut self, handle: u64, at: u32) {
        use crate::focus_flow::{Action, Context};
        let h = platform::hwnd(handle);
        let candidate = platform::candidate(h);
        let managed = self.previews.iter().find(|p| p.source.handle == handle);
        let action = crate::focus_flow::decide(Context {
            tracking: self.tracking.accepts(at),
            current: GetForegroundWindow() == h,
            eligible: candidate.is_some(),
            minimized: IsIconic(h) != 0,
            managed: managed.is_some(),
            presented: managed.is_some_and(|p| p.presented),
            parking: managed.is_some_and(|p| p.parking.is_some())
                || self.parking_checks.contains_key(&handle),
            pending_minimize: self.pending_minimize.iter().any(|p| p.0 == handle),
        });
        if action == Action::Ignore {
            return;
        }
        if !self.session.healthy() {
            self.block_tracking();
            return;
        }
        let result = match action {
            Action::EnrollVisible => self
                .enroll_source(candidate.unwrap(), Enrollment::Visible)
                .and_then(|()| {
                    self.active = Some(handle);
                    self.capture_app_window(handle)?;
                    self.save_preferences();
                    Ok(())
                }),
            Action::OpenApp => {
                let key = self
                    .previews
                    .iter()
                    .find(|p| p.source.handle == handle)
                    .unwrap()
                    .chrome
                    .app_key
                    .clone();
                self.activate_app(&key, Some(handle))
            }
            Action::Ignore => unreachable!(),
        };
        if let Err(error) = result {
            self.notice = format!("Foreground tracking: {error}");
        }
        self.layout();
    }
}
