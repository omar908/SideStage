//! Policy for native foreground changes. No keyboard/taskbar interception is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Ignore,
    WaitForEligibility,
    EnrollVisible,
    ReconcileManaged,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub tracking: bool,
    pub current: bool,
    pub eligible: bool,
    pub minimized: bool,
    pub managed: bool,
    pub parking: bool,
    pub pending_minimize: bool,
}
pub fn decide(c: Context) -> Action {
    if !c.tracking || !c.current {
        return Action::Ignore;
    }
    if c.minimized || c.parking || c.pending_minimize {
        return if c.managed {
            Action::WaitForEligibility
        } else {
            Action::Ignore
        };
    }
    if !c.eligible {
        return Action::WaitForEligibility;
    }
    if !c.managed {
        Action::EnrollVisible
    } else {
        Action::ReconcileManaged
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
            parking: false,
            pending_minimize: false,
        }
    }
    #[test]
    fn new_focus_enrolls_without_parking_or_switching_workspaces() {
        assert_eq!(decide(focused()), Action::EnrollVisible);
    }
    #[test]
    fn taskbar_and_alt_tab_reconcile_managed_windows() {
        let mut c = focused();
        c.managed = true;
        assert_eq!(decide(c), Action::ReconcileManaged);
        // Managed focus is reconciled even if Windows already restored the source.
        assert_eq!(decide(c), Action::ReconcileManaged);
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
            assert_eq!(
                decide(Context { managed: true, ..c }),
                if !c.tracking || !c.current {
                    Action::Ignore
                } else {
                    Action::WaitForEligibility
                }
            );
        }
    }
}

/// Retry only the same foreground event: one second for new sources, three seconds
/// for managed sources settling through the existing parking deadline.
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
    pub fn managed(window: u64, at: u32) -> Self {
        Self {
            window,
            at,
            remaining: 30,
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

/// Session-only group recency. Membership is re-evaluated at selection time, never
/// cached by window handle. This order is independent of sidebar presentation.
#[derive(Default)]
pub struct History {
    recent: Vec<String>,
}
impl History {
    pub fn used(&mut self, key: &str) {
        let key = crate::app_identity::key(key);
        self.recent.retain(|old| old != &key);
        self.recent.insert(0, key);
        self.recent.truncate(192);
    }
    pub fn clear(&mut self) {
        self.recent.clear();
    }
    pub fn destination(
        &self,
        active: Option<&str>,
        fallback: &str,
        mut contains: impl FnMut(&str) -> bool,
    ) -> String {
        if let Some(active) = active.filter(|key| contains(key)) {
            return active.into();
        }
        self.recent
            .iter()
            .find(|key| contains(key))
            .cloned()
            .unwrap_or_else(|| fallback.into())
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;
    #[test]
    fn current_group_wins_over_history_for_custom_and_app_groups() {
        let mut h = History::default();
        h.used("custom-group:1");
        h.used("editor.exe");
        for active in ["custom-group:1", "editor.exe"] {
            assert_eq!(h.destination(Some(active), "editor.exe", |_| true), active);
        }
    }
    #[test]
    fn taskbar_returns_to_last_containing_group_and_respects_explicit_app_switches() {
        let mut h = History::default();
        h.used("custom-group:1");
        h.used("other.exe");
        let contains = |key: &str| matches!(key, "custom-group:1" | "editor.exe");
        assert_eq!(
            h.destination(Some("other.exe"), "editor.exe", contains),
            "custom-group:1"
        );
        h.used("editor.exe");
        h.used("other.exe");
        assert_eq!(
            h.destination(Some("other.exe"), "editor.exe", contains),
            "editor.exe"
        );
        h.used("custom-group:1");
        h.used("custom-group:2");
        assert_eq!(
            h.destination(None, "editor.exe", |key| key.starts_with("custom-group:")),
            "custom-group:2"
        );
    }
    #[test]
    fn removed_deleted_or_no_longer_matching_groups_are_skipped_and_history_is_session_only() {
        let mut h = History::default();
        h.used("custom-group:1");
        h.used("custom-group:2");
        assert_eq!(
            h.destination(Some("custom-group:2"), "editor.exe", |key| key
                == "custom-group:1"),
            "custom-group:1"
        );
        assert_eq!(h.destination(None, "editor.exe", |_| false), "editor.exe");
        h.clear();
        assert_eq!(h.destination(None, "editor.exe", |_| true), "editor.exe");
        assert_eq!(
            History::default().destination(None, "editor.exe", |_| true),
            "editor.exe"
        );
    }
    #[test]
    fn choosing_destination_is_read_only_and_history_is_bounded_and_case_normalized() {
        let mut h = History::default();
        h.used(r"C:\Apps\Editor.exe");
        h.used("c:/apps/EDITOR.EXE");
        assert_eq!(h.recent.len(), 1);
        let before = h.recent.clone();
        h.destination(None, "fallback", |_| true);
        assert_eq!(h.recent, before);
        for n in 0..220 {
            h.used(&format!("custom-group:{n}"));
        }
        assert_eq!(h.recent.len(), 192);
    }
}

/// A minimize can transfer foreground automatically. Wait for newer user input
/// before interpreting that transfer as a request to open another stage.
#[derive(Default)]
pub struct MinimizeHandoff {
    since: Option<u32>,
    input_at_start: Option<u32>,
}
impl MinimizeHandoff {
    pub fn started(&mut self, at: u32, input: Option<u32>) {
        self.since = Some(at);
        self.input_at_start = input;
    }
    pub fn clear(&mut self) {
        self.since = None;
        self.input_at_start = None;
    }
    pub fn blocks(&mut self, event: u32, input: Option<u32>) -> bool {
        let Some(since) = self.since else {
            return false;
        };
        if (event.wrapping_sub(since) as i32) < 0 {
            return false;
        }
        let Some(input) = input else {
            self.clear();
            return false;
        };
        let new_input = self
            .input_at_start
            .map_or((input.wrapping_sub(since) as i32) > 0, |start| {
                input != start
            });
        if new_input {
            self.clear();
            return false;
        }
        true
    }
}
#[cfg(test)]
mod handoff_tests {
    use super::*;
    #[test]
    fn minimize_focus_handoff_does_not_route_until_a_new_click_or_key() {
        let mut handoff = MinimizeHandoff::default();
        assert!(!handoff.blocks(90, Some(80)));
        handoff.started(100, Some(99));
        assert!(handoff.blocks(101, Some(99)));
        assert!(handoff.blocks(105, Some(99))); // repeated programmatic foreground changes
        assert!(!handoff.blocks(110, Some(109))); // taskbar click or Alt+Tab
        assert!(!handoff.blocks(111, Some(109)));
    }
    #[test]
    fn stale_events_wraparound_and_missing_input_do_not_latch_routing_off() {
        let mut handoff = MinimizeHandoff::default();
        handoff.started(100, Some(99));
        assert!(!handoff.blocks(99, Some(98)));
        assert!(handoff.blocks(101, Some(99)));
        assert!(!handoff.blocks(102, None));
        assert!(!handoff.blocks(103, Some(100)));
        handoff.started(u32::MAX - 3, Some(u32::MAX - 4));
        assert!(handoff.blocks(1, Some(u32::MAX - 4)));
        assert!(!handoff.blocks(3, Some(2)));
        handoff.started(10, Some(9));
        handoff.clear();
        assert!(!handoff.blocks(11, Some(9)));
    }
}

#[cfg(test)]
mod first_selection_tests {
    use super::*;
    #[test]
    fn first_managed_selection_waits_for_parking_then_routes_without_another_event() {
        let mut c = Context {
            tracking: true,
            current: true,
            eligible: true,
            minimized: false,
            managed: true,
            parking: true,
            pending_minimize: false,
        };
        assert_eq!(decide(c), Action::WaitForEligibility);
        let mut retry = Readiness::managed(42, 100);
        for _ in 0..15 {
            assert_eq!(retry.next(42, true), Some((42, 100)));
        }
        c.parking = false;
        assert_eq!(decide(c), Action::ReconcileManaged);
        c.pending_minimize = true;
        assert_eq!(decide(c), Action::WaitForEligibility);
        c.pending_minimize = false;
        c.eligible = false;
        assert_eq!(decide(c), Action::WaitForEligibility);
        c.eligible = true;
        assert_eq!(decide(c), Action::ReconcileManaged);
        assert!(retry.next(43, true).is_none());
    }
    #[test]
    fn managed_readiness_expires_or_cancels_when_focus_or_tracking_changes() {
        let mut retry = Readiness::managed(42, 100);
        for _ in 0..30 {
            assert!(retry.next(42, true).is_some());
        }
        assert!(retry.next(42, true).is_none());
        let mut retry = Readiness::managed(42, 100);
        assert!(retry.next(42, false).is_none());
        assert!(retry.next(42, true).is_none());
    }
    #[test]
    fn first_new_input_is_accepted_even_if_its_tick_precedes_the_minimize_event_tick() {
        let mut guard = MinimizeHandoff::default();
        guard.started(130, Some(100));
        assert!(guard.blocks(131, Some(100)));
        assert!(!guard.blocks(140, Some(116)));
        guard.started(200, Some(210));
        assert!(guard.blocks(201, Some(210)));
        assert!(!guard.blocks(220, Some(190))); // last-input values need not be monotonic
    }
}
