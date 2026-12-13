//! Timer adapter for the shared Session activation checks; no idle polling.
use super::*;
pub(super) const TIMER: usize = 10;
impl App {
    pub(super) unsafe fn sync_activation_timer(&mut self) {
        let needed = self.session.has_activation_checks()
            && !self.tracking.suspended()
            && !self.tracking.blocked()
            && !self.fullscreen_pause.paused;
        if needed && !self.activation_timer {
            self.activation_timer = SetTimer(self.window, TIMER, 100, None) != 0;
            if !self.activation_timer {
                self.session.cancel_activation_checks();
                self.notice = "Could not schedule maximized-window bounds verification".into();
            }
        } else if !needed && self.activation_timer {
            KillTimer(self.window, TIMER);
            self.activation_timer = false;
        }
    }
    pub(super) unsafe fn check_activation_bounds(&mut self) {
        if self.tracking.suspended() || self.tracking.blocked() || self.fullscreen_pause.paused {
            self.session.cancel_activation_checks();
        } else {
            let presented = self
                .previews
                .iter()
                .filter(|p| p.presented && p.parking.is_none())
                .map(|p| p.source.handle)
                .collect::<Vec<_>>();
            if let Err(error) = self.session.poll_activation_checks(&presented) {
                self.notice = error;
            }
        }
        self.sync_activation_timer();
    }
}
