//! Policy for native foreground changes. No keyboard/taskbar interception is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Ignore,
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
    if !c.tracking || !c.current || !c.eligible || c.minimized || c.parking || c.pending_minimize {
        return Action::Ignore;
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
                eligible: false,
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
