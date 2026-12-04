//! Guarded one-shot startup collection policy; never repeats after wake or failure.
#[derive(Default)]
pub struct Flow {
    claimed: bool,
    since: Option<u64>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    ShowDesktop,
    TimedOut,
    Idle,
}
impl Flow {
    pub fn claim(&mut self, enabled: bool, safe: bool) -> bool {
        if self.claimed {
            return false;
        }
        self.claimed = true;
        enabled && safe
    }
    pub fn collecting(&mut self, now: u64) {
        self.since = Some(now);
    }
    pub fn cancel(&mut self) {
        self.since = None;
    }
    pub fn poll(&mut self, now: u64, ready: bool, safe: bool) -> Step {
        let Some(since) = self.since else {
            return Step::Idle;
        };
        if !safe {
            self.cancel();
            return Step::Idle;
        }
        let elapsed = now.saturating_sub(since);
        if ready && elapsed >= 250 {
            self.cancel();
            Step::ShowDesktop
        } else if elapsed >= 10_000 {
            self.cancel();
            Step::TimedOut
        } else {
            Step::Wait
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_out_and_recovery_block_startup_and_never_repeat() {
        for (e, s) in [(false, true), (true, false)] {
            let mut f = Flow::default();
            assert!(!f.claim(e, s));
            assert!(!f.claim(true, true));
        }
        let mut f = Flow::default();
        assert!(f.claim(true, true));
        assert!(!f.claim(true, true));
    }
    #[test]
    fn desktop_waits_for_verified_parking_and_runs_once() {
        let mut f = Flow::default();
        f.collecting(100);
        assert_eq!(f.poll(200, true, true), Step::Wait);
        assert_eq!(f.poll(500, false, true), Step::Wait);
        assert_eq!(f.poll(600, true, true), Step::ShowDesktop);
        assert_eq!(f.poll(700, true, true), Step::Idle);
    }
    #[test]
    fn timeout_pause_and_cancel_do_not_show_desktop_later() {
        let mut f = Flow::default();
        f.collecting(0);
        assert_eq!(f.poll(10_000, false, true), Step::TimedOut);
        assert_eq!(f.poll(10_001, true, true), Step::Idle);
        f.collecting(0);
        assert_eq!(f.poll(500, true, false), Step::Idle);
        f.collecting(0);
        f.cancel();
        assert_eq!(f.poll(500, true, true), Step::Idle);
    }
}
