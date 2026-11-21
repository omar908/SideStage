//! Acknowledge asynchronous restore/parking before attaching the final preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    Park,
    Attach,
    Timeout,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Restoring,
    Parking,
    Done,
}
pub struct Progress {
    phase: Phase,
    previous: Option<[i32; 4]>,
}
impl Progress {
    pub fn new() -> Self {
        Self {
            phase: Phase::Restoring,
            previous: None,
        }
    }
    pub fn poll(
        &mut self,
        elapsed: std::time::Duration,
        normal: bool,
        offscreen: bool,
        bounds: [i32; 4],
    ) -> Step {
        if self.phase == Phase::Done {
            return Step::Wait;
        }
        if elapsed >= std::time::Duration::from_secs(3) {
            self.phase = Phase::Done;
            return Step::Timeout;
        }
        if !normal || (self.phase == Phase::Parking && !offscreen) {
            self.previous = None;
            return Step::Wait;
        }
        let settled = self.previous == Some(bounds);
        self.previous = Some(bounds);
        if !settled {
            return Step::Wait;
        }
        self.previous = None;
        match self.phase {
            Phase::Restoring => {
                self.phase = Phase::Parking;
                Step::Park
            }
            Phase::Parking => {
                self.phase = Phase::Done;
                Step::Attach
            }
            Phase::Done => Step::Wait,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn minimized_or_unsettled_sources_cannot_attach_a_preview() {
        let mut p = Progress::new();
        let on = [20, 30, 820, 630];
        let off = [-900, 30, -100, 630];
        let t = Duration::from_millis(100);
        assert_eq!(p.poll(t, false, false, on), Step::Wait);
        assert_eq!(p.poll(t, true, false, on), Step::Wait);
        assert_eq!(p.poll(t, true, false, [20, 30, 900, 700]), Step::Wait);
        assert_eq!(p.poll(t, true, false, on), Step::Wait);
        assert_eq!(p.poll(t, true, false, on), Step::Park);
        assert_eq!(p.poll(t, true, false, on), Step::Wait);
        assert_eq!(p.poll(t, true, true, off), Step::Wait);
        assert_eq!(p.poll(t, true, true, off), Step::Attach);
        assert_eq!(p.poll(t, true, true, off), Step::Wait);
    }
    #[test]
    fn a_reminimize_resets_confirmation_and_timeout_is_bounded() {
        let mut p = Progress::new();
        let a = [0, 0, 800, 600];
        let t = Duration::from_millis(100);
        assert_eq!(p.poll(t, true, false, a), Step::Wait);
        assert_eq!(p.poll(t, false, false, a), Step::Wait);
        assert_eq!(p.poll(t, true, false, a), Step::Wait);
        assert_eq!(
            p.poll(Duration::from_secs(3), true, false, a),
            Step::Timeout
        );
        assert_eq!(p.poll(Duration::from_secs(4), true, false, a), Step::Wait);
    }
}
