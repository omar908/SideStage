//! Fail-closed watchdog policy. The supplied clock must measure awake time only.
use std::time::Duration;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Heartbeat,
    Poll,
    ParentExited,
    Stop,
    Fault,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Continue,
    Recover,
}
pub struct Watchdog {
    last: Duration,
    recovered: bool,
}
impl Watchdog {
    pub fn new(now: Duration) -> Self {
        Self {
            last: now,
            recovered: false,
        }
    }
    pub fn observe(&mut self, event: Event, now: Option<Duration>) -> Decision {
        let recover = if self.recovered {
            true
        } else if let Some(now) = now {
            if now < self.last || matches!(event, Event::ParentExited | Event::Stop | Event::Fault)
            {
                true
            } else if event == Event::Heartbeat {
                self.last = now;
                false
            } else {
                now.saturating_sub(self.last) >= Duration::from_secs(8)
            }
        } else {
            true
        };
        self.recovered |= recover;
        if recover {
            Decision::Recover
        } else {
            Decision::Continue
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }
    #[test]
    fn sleeping_does_not_expire_an_awake_deadline_but_a_real_freeze_does() {
        let mut w = Watchdog::new(secs(100));
        assert_eq!(w.observe(Event::Poll, Some(secs(104))), Decision::Continue);
        // Hours of sleep do not advance QueryUnbiasedInterruptTime.
        assert_eq!(w.observe(Event::Poll, Some(secs(104))), Decision::Continue);
        assert_eq!(
            w.observe(Event::Heartbeat, Some(secs(105))),
            Decision::Continue
        );
        assert_eq!(w.observe(Event::Poll, Some(secs(112))), Decision::Continue);
        assert_eq!(w.observe(Event::Poll, Some(secs(113))), Decision::Recover);
    }
    #[test]
    fn death_stop_wait_errors_and_clock_failure_always_recover() {
        for event in [Event::ParentExited, Event::Stop, Event::Fault] {
            assert_eq!(
                Watchdog::new(secs(10)).observe(event, Some(secs(10))),
                Decision::Recover
            );
        }
        assert_eq!(
            Watchdog::new(secs(10)).observe(Event::Heartbeat, None),
            Decision::Recover
        );
        assert_eq!(
            Watchdog::new(secs(10)).observe(Event::Poll, Some(secs(9))),
            Decision::Recover
        );
    }
    #[test]
    fn late_heartbeats_cannot_rearm_a_guard_that_has_intervened() {
        let mut w = Watchdog::new(secs(1));
        assert_eq!(w.observe(Event::Poll, Some(secs(9))), Decision::Recover);
        assert_eq!(
            w.observe(Event::Heartbeat, Some(secs(10))),
            Decision::Recover
        );
    }
}
