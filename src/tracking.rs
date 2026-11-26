//! Tracking policy and source ownership, independent of Win32/UI/rendering.
//! Source installation is injected so the lifecycle can be regression-tested without desktop hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    MinimizeStarted { window: u64, at: u32 },
    ForegroundChanged { window: u64, at: u32 },
}
pub struct Tracker<T> {
    source: Option<T>,
    requested: bool,
    suspended: bool,
    blocked: bool,
    since: u32,
}
impl<T> Default for Tracker<T> {
    fn default() -> Self {
        Self {
            source: None,
            requested: false,
            suspended: false,
            blocked: false,
            since: 0,
        }
    }
}
impl<T> Tracker<T> {
    pub fn enabled(&self) -> bool {
        self.requested && !self.suspended && !self.blocked && self.source.is_some()
    }
    pub fn control_pauses(&self, resuming: bool) -> bool {
        self.enabled() || (self.requested && resuming)
    }
    /// Preserve the existing exclusion for app-triggered minimize events.
    pub fn accepts_minimize(&self, at: u32, ignored_age: Option<std::time::Duration>) -> bool {
        self.accepts(at)
            && ignored_age.is_none_or(|age| age >= std::time::Duration::from_millis(1500))
    }
    pub fn requested(&self) -> bool {
        self.requested
    }
    pub fn suspended(&self) -> bool {
        self.suspended
    }
    pub fn blocked(&self) -> bool {
        self.blocked
    }
    pub fn source(&self) -> Option<&T> {
        if self.enabled() {
            self.source.as_ref()
        } else {
            None
        }
    }
    pub fn accepts(&self, at: u32) -> bool {
        self.enabled() && (at.wrapping_sub(self.since) as i32) >= 0
    }
    pub fn enable(
        &mut self,
        at: u32,
        healthy: bool,
        install: impl FnOnce() -> Result<T, String>,
    ) -> Result<(), String> {
        if self.blocked || !healthy {
            self.block();
            return Err("Recovery guard unavailable; restart before enabling tracking".into());
        }
        self.requested = true;
        self.suspended = false;
        if self.source.is_none() {
            self.source = Some(install()?);
            self.since = at;
        }
        Ok(())
    }
    pub fn pause(&mut self) {
        self.requested = false;
        drop(self.source.take());
    }
    pub fn suspend(&mut self) {
        self.suspended = true;
        drop(self.source.take());
    }
    pub fn block(&mut self) {
        self.blocked = true;
        self.pause();
    }
    pub fn rebind(
        &mut self,
        at: u32,
        healthy: bool,
        install: impl FnOnce() -> Result<T, String>,
    ) -> Result<(), String> {
        // A source's Drop clears native callback routing. Never drop it after installing its replacement.
        drop(self.source.take());
        if self.blocked || !healthy {
            self.block();
            return Err("Recovery guard intervened; tracking requires restart".into());
        }
        if self.requested {
            self.source = Some(install()?);
            self.since = at;
        }
        self.suspended = false;
        Ok(())
    }
}
#[derive(Default)]
pub struct Refresh {
    pending: bool,
    attempts: u8,
    resumed: bool,
}
impl Refresh {
    pub fn suspend(&mut self) {
        self.pending = false;
        self.attempts = 0;
        self.resumed = false;
    }
    pub fn complete(&mut self) {
        self.pending = false;
        self.resumed = true;
    }
    pub fn needs_interactive_resume(&self, suspended: bool) -> bool {
        suspended || !self.resumed
    }

    pub fn pending(&self) -> bool {
        self.pending
    }
    pub fn request(&mut self) -> bool {
        if self.pending {
            return false;
        }
        self.pending = true;
        self.attempts = 0;
        true
    }
    pub fn begin(&mut self) -> bool {
        if !self.pending || self.attempts >= 3 {
            return false;
        }
        self.attempts += 1;
        true
    }
    pub fn retry(&self) -> bool {
        self.pending && self.attempts < 3
    }
    pub fn cancel(&mut self) {
        self.pending = false;
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Display {
    pub device: String,
    pub bounds: [i32; 4],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topology {
    Same,
    Changed,
    Unavailable,
}
pub fn topology(previous: &[Display], current: &[Display]) -> Topology {
    if current.is_empty() {
        return Topology::Unavailable;
    }
    let mut a = previous.to_vec();
    let mut b = current.to_vec();
    a.sort();
    b.sort();
    if a == b {
        Topology::Same
    } else {
        Topology::Changed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};
    struct Source(Rc<RefCell<Vec<&'static str>>>);
    impl Drop for Source {
        fn drop(&mut self) {
            self.0.borrow_mut().push("drop");
        }
    }
    fn install(log: &Rc<RefCell<Vec<&'static str>>>) -> Result<Source, String> {
        log.borrow_mut().push("install");
        Ok(Source(log.clone()))
    }
    #[test]
    fn enrollment_is_opt_in_and_timestamp_filter_preserves_wraparound_behavior() {
        let mut t = Tracker::default();
        assert!(!t.accepts(10));
        t.enable(u32::MAX - 4, true, || Ok(())).unwrap();
        assert!(t.accepts(u32::MAX - 4));
        assert!(t.accepts(3));
        assert!(!t.accepts(u32::MAX - 5));
        t.pause();
        assert!(!t.accepts(3));
    }
    #[test]
    fn app_triggered_minimizes_keep_the_existing_exclusion_window() {
        let mut t = Tracker::default();
        t.enable(100, true, || Ok(())).unwrap();
        for ms in [0, 100, 1499] {
            assert!(!t.accepts_minimize(101, Some(std::time::Duration::from_millis(ms))));
        }
        assert!(t.accepts_minimize(101, Some(std::time::Duration::from_millis(1500))));
        assert!(!t.accepts_minimize(99, None));
        t.pause();
        assert!(!t.accepts_minimize(101, None));
    }
    #[test]
    fn exhausted_resume_attempts_offer_resume_rather_than_a_misleading_pause_action() {
        let mut t = Tracker::default();
        t.enable(1, true, || Ok(())).unwrap();
        t.suspend();
        assert!(t.control_pauses(true));
        assert!(!t.control_pauses(false));
        assert!(t.rebind(2, true, || Err("Hooks not ready".into())).is_err());
        assert!(t.requested());
        assert!(!t.control_pauses(false));
        t.enable(3, true, || Ok(())).unwrap();
        assert!(t.control_pauses(false));
        t.pause();
        assert!(!t.control_pauses(true));
    }
    #[test]
    fn healthy_resume_rebinds_only_requested_tracking_and_discards_old_events() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut t = Tracker::default();
        t.enable(100, true, || install(&log)).unwrap();
        t.suspend();
        assert!(t.requested());
        assert!(t.suspended());
        assert!(!t.enabled());
        t.rebind(500, true, || install(&log)).unwrap();
        assert!(t.enabled());
        assert!(!t.accepts(499));
        assert!(t.accepts(500));
        assert_eq!(*log.borrow(), vec!["install", "drop", "install"]);
    }
    #[test]
    fn paused_tracking_is_never_silently_reenabled_by_resume() {
        let mut t = Tracker::default();
        t.enable(1, true, || Ok(())).unwrap();
        t.pause();
        t.suspend();
        t.rebind(10, true, || panic!("Paused before sleep"))
            .unwrap();
        assert!(!t.enabled());
        assert!(!t.requested());
        t.enable(20, true, || Ok(())).unwrap();
        t.suspend();
        t.pause();
        t.rebind(30, true, || panic!("Paused while resuming"))
            .unwrap();
        assert!(!t.enabled());
    }
    #[test]
    fn refresh_without_suspend_drops_the_old_source_before_installing_the_new_one() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut t = Tracker::default();
        t.enable(1, true, || install(&log)).unwrap();
        t.rebind(2, true, || {
            assert_eq!(*log.borrow(), vec!["install", "drop"]);
            install(&log)
        })
        .unwrap();
        assert!(t.source().is_some());
    }
    #[test]
    fn failed_hook_installation_is_not_active_and_can_be_retried_without_losing_intent() {
        let mut t = Tracker::default();
        t.enable(1, true, || Ok(())).unwrap();
        t.suspend();
        assert!(t
            .rebind(2, true, || Err("Hook unavailable".into()))
            .is_err());
        assert!(!t.enabled());
        assert!(t.requested());
        t.rebind(3, true, || Ok(())).unwrap();
        assert!(t.enabled());
    }
    #[test]
    fn recovery_intervention_cannot_be_rearmed_by_resume_or_manual_enable() {
        let mut t = Tracker::default();
        t.enable(1, true, || Ok(())).unwrap();
        t.suspend();
        assert!(t.rebind(2, false, || panic!("Unhealthy guard")).is_err());
        assert!(t.blocked());
        assert!(t
            .rebind(3, true, || panic!("Intervention is latched"))
            .is_err());
        assert!(t.enable(4, true, || panic!("Must restart")).is_err());
        assert!(!t.requested());
    }
    #[test]
    fn resume_requests_coalesce_and_retries_are_bounded() {
        let mut r = Refresh::default();
        assert!(r.request());
        assert!(!r.request());
        for _ in 0..3 {
            assert!(r.begin());
        }
        assert!(!r.retry());
        assert!(!r.begin());
        r.cancel();
        assert!(!r.begin());
        assert!(r.request());
        assert!(r.begin());
    }
    #[test]
    fn interactive_resume_does_not_rebind_a_second_time_after_automatic_resume() {
        let mut r = Refresh::default();
        assert!(r.needs_interactive_resume(false));
        assert!(r.request());
        assert!(r.begin());
        r.complete();
        assert!(!r.needs_interactive_resume(false));
        r.suspend();
        assert!(r.needs_interactive_resume(true));
        assert!(r.request());
        assert!(!r.request());
        r.complete();
        assert!(!r.needs_interactive_resume(false));
        // Missing the suspend broadcast still allows a new automatic resume request.
        assert!(r.request());
        assert!(r.begin());
    }
    #[test]
    fn topology_ignores_enumeration_order_but_retains_real_display_change_safeguard() {
        let a = Display {
            device: "A".into(),
            bounds: [0, 0, 1920, 1080],
        };
        let b = Display {
            device: "B".into(),
            bounds: [-1920, 0, 0, 1080],
        };
        assert_eq!(
            topology(&[a.clone(), b.clone()], &[b.clone(), a.clone()]),
            Topology::Same
        );
        assert_eq!(
            topology(&[a.clone(), b], std::slice::from_ref(&a)),
            Topology::Changed
        );
        assert_eq!(
            topology(std::slice::from_ref(&a), &[]),
            Topology::Unavailable
        );
        let changed = Display {
            bounds: [0, 0, 2560, 1600],
            ..a.clone()
        };
        assert_eq!(topology(&[a], &[changed]), Topology::Changed);
    }
}
