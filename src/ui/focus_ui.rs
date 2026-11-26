//! Native foreground reconciliation, sharing enrollment and app activation actions.
use super::*;
pub(super) const TIMER: usize = 8;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Enrollment {
    Park,
    Minimized,
    Visible,
}
impl App {
    pub(super) unsafe fn cancel_foreground_retry(&mut self) {
        self.focus_readiness = None;
        KillTimer(self.window, TIMER);
    }
    pub(super) unsafe fn queue_foreground(&mut self, handle: u64, at: u32) {
        self.cancel_foreground_retry();
        if self.follow_foreground(handle, at) {
            self.focus_readiness = Some(crate::focus_flow::Readiness::new(handle, at));
            SetTimer(self.window, TIMER, 100, None);
        }
    }
    pub(super) unsafe fn retry_foreground(&mut self) {
        let Some(mut pending) = self.focus_readiness.take() else {
            KillTimer(self.window, TIMER);
            return;
        };
        let accepting = self.tracking.accepts(pending.timestamp());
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
            Action::Ignore | Action::WaitForEligibility => unreachable!(),
        };
        if let Err(error) = result {
            self.notice = format!("Foreground tracking: {error}");
        }
        self.layout();
        false
    }
}
