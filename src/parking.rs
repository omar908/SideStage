//! Bounded off-screen placement and asynchronous final-bounds confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub right: i32,
}
pub fn margin(window_dpi: u32, monitor_dpi: u32) -> i32 {
    let dpi = window_dpi.max(monitor_dpi).clamp(96, 960);
    (256_u64 * dpi as u64).div_ceil(96) as i32
}
impl Target {
    pub fn new(virtual_left: i32, window_dpi: u32, monitor_dpi: u32) -> Self {
        Self {
            right: virtual_left.saturating_sub(margin(window_dpi, monitor_dpi)),
        }
    }
    pub fn x(self, width: i32) -> i32 {
        self.right.saturating_sub(width)
    }
    pub fn contains(self, bounds: [i32; 4]) -> bool {
        bounds[2] > bounds[0] && bounds[3] > bounds[1] && bounds[2] <= self.right
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    Park,
    Attach,
    Correct,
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
    corrections: u8,
}
impl Progress {
    pub fn new() -> Self {
        Self {
            phase: Phase::Restoring,
            previous: None,
            corrections: 0,
        }
    }
    pub fn verifying() -> Self {
        Self {
            phase: Phase::Parking,
            previous: None,
            corrections: 0,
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
        if !normal {
            self.previous = None;
            return Step::Wait;
        }
        let settled = self.previous == Some(bounds);
        self.previous = Some(bounds);
        if !settled {
            return Step::Wait;
        }
        self.previous = None;
        if self.phase == Phase::Parking && !offscreen {
            if self.corrections < 3 {
                self.corrections += 1;
                return Step::Correct;
            }
            return Step::Wait;
        }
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
/// Parking work is bounded by active processing time across an explicit suspend/resume.
pub struct Deadline {
    started: std::time::Instant,
    frozen: Option<std::time::Duration>,
}
impl Deadline {
    pub fn new() -> Self {
        Self {
            started: std::time::Instant::now(),
            frozen: None,
        }
    }
    fn elapsed_at(&self, now: std::time::Instant) -> std::time::Duration {
        self.frozen
            .unwrap_or_else(|| now.saturating_duration_since(self.started))
    }
    pub fn elapsed(&self) -> std::time::Duration {
        self.elapsed_at(std::time::Instant::now())
    }
    fn pause_at(&mut self, now: std::time::Instant) {
        if self.frozen.is_none() {
            self.frozen = Some(self.elapsed_at(now));
        }
    }
    pub fn pause(&mut self) {
        self.pause_at(std::time::Instant::now());
    }
    fn resume_at(&mut self, now: std::time::Instant) {
        if let Some(elapsed) = self.frozen.take() {
            self.started = now.checked_sub(elapsed).unwrap_or(now);
        }
    }
    pub fn resume(&mut self) {
        self.resume_at(std::time::Instant::now());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn sleep_does_not_expire_pending_parking_and_duplicate_notifications_do_not_reset_work() {
        let base = std::time::Instant::now();
        let mut deadline = Deadline {
            started: base,
            frozen: None,
        };
        deadline.pause_at(base + Duration::from_millis(500));
        deadline.pause_at(base + Duration::from_secs(3600));
        assert_eq!(
            deadline.elapsed_at(base + Duration::from_secs(3600)),
            Duration::from_millis(500)
        );
        deadline.resume_at(base + Duration::from_secs(3600));
        deadline.resume_at(base + Duration::from_secs(3601));
        assert_eq!(
            deadline.elapsed_at(base + Duration::from_secs(3601)),
            Duration::from_millis(1500)
        );
        assert_eq!(
            deadline.elapsed_at(base + Duration::from_millis(3602500)),
            Duration::from_secs(3)
        );
    }
    #[test]
    fn clearance_scales_in_physical_pixels_and_covers_dpi_unaware_sources() {
        for (dpi, pixels) in [
            (96, 256),
            (120, 320),
            (144, 384),
            (192, 512),
            (216, 576),
            (288, 768),
        ] {
            assert_eq!(margin(dpi, dpi), pixels);
            assert_eq!(margin(96, dpi), pixels);
            assert_eq!(margin(dpi, 96), pixels);
        }
        assert_eq!(margin(0, 0), 256);
        assert_eq!(margin(u32::MAX, u32::MAX), 2560);
    }
    #[test]
    fn targets_use_the_whole_virtual_desktop_and_the_actual_final_width() {
        for left in [0, -1920, -3840] {
            let target = Target::new(left, 96, 216);
            for width in [640, 1600, 2560, 3840] {
                let x = target.x(width);
                assert!(target.contains([x, 50, x + width, 950]));
                assert_eq!(x + width, left - 576);
            }
            // Old 100-physical-pixel parking can be off screen but lacks the new clearance.
            assert!(!target.contains([left - 1100, 50, left - 100, 950]));
            let x = target.x(1600);
            let enlarged = [x, 50, x + 2000, 950];
            assert!(!target.contains(enlarged));
            let corrected_x = target.x(enlarged[2] - enlarged[0]);
            assert!(target.contains([corrected_x, 50, corrected_x + 2000, 950]));
        }
    }
    #[test]
    fn checking_a_move_waits_for_stable_full_clearance_before_accepting() {
        let target = Target::new(0, 216, 96);
        let short = [-1800, 20, -200, 920];
        let settled = [target.x(1600), 20, target.right, 920];
        let mut check = Progress::verifying();
        let t = Duration::from_millis(100);
        assert_eq!(
            check.poll(t, true, target.contains(short), short),
            Step::Wait
        );
        assert_eq!(
            check.poll(t, true, target.contains(short), short),
            Step::Correct
        );
        assert_eq!(
            check.poll(t, true, target.contains(settled), settled),
            Step::Wait
        );
        assert_eq!(
            check.poll(t, true, target.contains(settled), settled),
            Step::Attach
        );
        assert_eq!(check.poll(t, true, true, settled), Step::Wait);
    }
    #[test]
    fn correction_attempts_are_bounded_and_timeout_is_not_restarted() {
        let mut check = Progress::verifying();
        let bounds = [-1000, 20, 100, 920];
        let mut corrections = 0;
        for n in 1..20 {
            match check.poll(Duration::from_millis(n * 100), true, false, bounds) {
                Step::Correct => corrections += 1,
                Step::Wait => {}
                other => panic!("Unexpected {other:?}"),
            }
        }
        assert_eq!(corrections, 3);
        assert_eq!(
            check.poll(Duration::from_secs(3), true, false, bounds),
            Step::Timeout
        );
        assert_eq!(
            check.poll(Duration::from_secs(4), true, false, bounds),
            Step::Wait
        );
    }
    #[test]
    fn verified_regular_parking_never_repeats_the_restore_or_size_request() {
        let mut check = Progress::verifying();
        let bounds = [-2400, 20, -800, 920];
        let t = Duration::from_millis(100);
        assert_eq!(check.poll(t, false, true, bounds), Step::Wait);
        assert_eq!(check.poll(t, true, true, bounds), Step::Wait);
        assert_eq!(
            check.poll(t, true, true, [-2401, 20, -801, 920]),
            Step::Wait
        );
        assert_eq!(check.poll(t, true, true, bounds), Step::Wait);
        assert_eq!(check.poll(t, true, true, bounds), Step::Attach);
    }
    #[test]
    fn a_target_retains_source_monitor_clearance_after_offscreen_dpi_changes() {
        let target = Target::new(-2560, 96, 216);
        let low_dpi_target = Target::new(-2560, 96, 96);
        let bounds = [low_dpi_target.x(1600), 0, low_dpi_target.right, 900];
        assert!(low_dpi_target.contains(bounds));
        assert!(!target.contains(bounds));
        assert!(!target.contains([0, 0, 0, 900]));
    }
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
