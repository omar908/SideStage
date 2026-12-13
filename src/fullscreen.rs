//! Fullscreen policy independent of window management, rendering and user enrollment state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Enter,
    Exit,
    Unchanged,
}
#[derive(Default)]
pub struct State {
    pub enabled: bool,
    pub paused: bool,
    since: Option<u32>,
}
impl State {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Default::default()
        }
    }
    pub fn update(&mut self, fullscreen: bool, at: u32) -> Transition {
        let next = self.enabled && fullscreen;
        if next == self.paused {
            return Transition::Unchanged;
        }
        self.paused = next;
        self.since = Some(at);
        if next {
            Transition::Enter
        } else {
            Transition::Exit
        }
    }
    pub fn accepts(&self, at: u32) -> bool {
        !self.paused
            && self
                .since
                .is_none_or(|since| (at.wrapping_sub(since) as i32) >= 0)
    }
}
/// Full monitor bounds, never the reserved work area. Maximized windows
/// remain ordinary windows; borderless and exclusive fullscreen are both eligible.
pub fn covers_monitor(window: [i32; 4], monitor: [i32; 4], maximized: bool) -> bool {
    if maximized {
        return false;
    }
    window[2] > window[0]
        && window[3] > window[1]
        && window
            .iter()
            .zip(monitor)
            .all(|(a, b)| (*a as i64 - b as i64).abs() <= 2)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ending_fullscreen_does_not_enable_user_paused_or_recovery_blocked_tracking() {
        for blocked in [false, true] {
            let mut tracker = crate::tracking::Tracker::<()>::default();
            tracker.enable(0, true, || Ok(())).unwrap();
            tracker.pause();
            if blocked {
                tracker.block();
            }
            let mut state = State::new(true);
            state.update(true, 10);
            state.update(false, 20);
            assert!(!tracker.enabled());
            assert!(!tracker.requested());
            assert_eq!(tracker.blocked(), blocked);
            assert!(state.accepts(20));
        }
    }
    #[test]
    fn fullscreen_and_borderless_match_full_monitor_but_maximized_and_snapped_do_not() {
        for monitor in [[0, 0, 1920, 1080], [-2560, 0, 0, 1600], [0, 0, 3840, 2160]] {
            assert!(covers_monitor(monitor, monitor, false));
            assert!(!covers_monitor(monitor, monitor, true));
            let work = [monitor[0] + 260, monitor[1], monitor[2], monitor[3] - 48];
            assert!(!covers_monitor(work, monitor, false));
            assert!(!covers_monitor([0, 0, 0, 0], monitor, false));
        }
    }
    #[test]
    fn optional_pause_is_idempotent_and_disabling_it_resumes() {
        let mut state = State::default();
        assert_eq!(state.update(true, 10), Transition::Unchanged);
        state.enabled = true;
        assert_eq!(state.update(true, 20), Transition::Enter);
        assert_eq!(state.update(true, 30), Transition::Unchanged);
        assert!(!state.accepts(40));
        state.enabled = false;
        assert_eq!(state.update(true, 50), Transition::Exit);
        assert!(!state.accepts(40));
        assert!(state.accepts(50));
    }
    #[test]
    fn leaving_fullscreen_drops_queued_events_across_clock_wrap() {
        let mut state = State {
            enabled: true,
            ..Default::default()
        };
        state.update(true, u32::MAX - 10);
        state.update(false, 4);
        assert!(!state.accepts(u32::MAX - 1));
        assert!(state.accepts(5));
        assert_eq!(state.update(false, 6), Transition::Unchanged);
    }
}
