//! Policy for native foreground changes. No keyboard/taskbar interception is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Ignore,
    WaitForEligibility,
    EnrollVisible,
    OpenApp,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub tracking: bool,
    pub current: bool,
    pub eligible: bool,
    pub minimized: bool,
    pub managed: bool,
    pub presented: bool,
    pub parking: bool,
    pub pending_minimize: bool,
}
pub fn decide(c: Context) -> Action {
    if !c.tracking || !c.current || c.minimized || c.parking || c.pending_minimize {
        return Action::Ignore;
    }
    if !c.eligible {
        return if c.managed {
            Action::Ignore
        } else {
            Action::WaitForEligibility
        };
    }
    if !c.managed {
        Action::EnrollVisible
    } else if !c.presented {
        Action::OpenApp
    } else {
        Action::Ignore
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn focused() -> Context {
        Context {
            tracking: true,
            current: true,
            eligible: true,
            minimized: false,
            managed: false,
            presented: false,
            parking: false,
            pending_minimize: false,
        }
    }
    #[test]
    fn new_focus_enrolls_without_parking_or_switching_workspaces() {
        assert_eq!(decide(focused()), Action::EnrollVisible);
    }
    #[test]
    fn taskbar_and_alt_tab_share_app_activation_only_for_parked_members() {
        let mut c = focused();
        c.managed = true;
        assert_eq!(decide(c), Action::OpenApp);
        c.presented = true;
        assert_eq!(decide(c), Action::Ignore);
    }
    #[test]
    fn paused_stale_ineligible_and_inflight_events_never_activate() {
        let base = focused();
        for c in [
            Context {
                tracking: false,
                ..base
            },
            Context {
                current: false,
                ..base
            },
            Context {
                minimized: true,
                ..base
            },
            Context {
                parking: true,
                ..base
            },
            Context {
                pending_minimize: true,
                ..base
            },
        ] {
            assert_eq!(decide(c), Action::Ignore);
            assert_eq!(decide(Context { managed: true, ..c }), Action::Ignore);
        }
    }
}

/// Only retry the same foreground event, for at most one second at 100ms intervals.
pub struct Readiness {
    window: u64,
    at: u32,
    remaining: u8,
}
impl Readiness {
    pub fn new(window: u64, at: u32) -> Self {
        Self {
            window,
            at,
            remaining: 10,
        }
    }
    pub fn next(&mut self, current: u64, accepting: bool) -> Option<(u64, u32)> {
        if current != self.window || !accepting || self.remaining == 0 {
            self.remaining = 0;
            return None;
        }
        self.remaining -= 1;
        Some((self.window, self.at))
    }
    pub fn timestamp(&self) -> u32 {
        self.at
    }
}
#[cfg(test)]
mod readiness_tests {
    use super::*;
    fn context(eligible: bool) -> Context {
        Context {
            tracking: true,
            current: true,
            eligible,
            minimized: false,
            managed: false,
            presented: false,
            parking: false,
            pending_minimize: false,
        }
    }
    #[test]
    fn a_new_window_can_become_ready_without_another_focus_event() {
        assert_eq!(decide(context(false)), Action::WaitForEligibility);
        let mut pending = Readiness::new(42, 123);
        assert_eq!(pending.next(42, true), Some((42, 123)));
        assert_eq!(decide(context(true)), Action::EnrollVisible);
    }
    #[test]
    fn readiness_wait_is_bounded_and_does_not_follow_a_different_window() {
        let mut pending = Readiness::new(42, 123);
        for _ in 0..10 {
            assert!(pending.next(42, true).is_some());
        }
        assert!(pending.next(42, true).is_none());
        let mut pending = Readiness::new(42, 123);
        assert!(pending.next(43, true).is_none());
        assert!(pending.next(42, true).is_none());
    }
    #[test]
    fn pause_or_suspend_cancels_the_original_event() {
        let mut pending = Readiness::new(42, 123);
        assert!(pending.next(42, false).is_none());
        assert!(pending.next(42, true).is_none());
    }
}
