//! Bounded post-activation verification, independent of Win32 or app identity.
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    Correct([i32; 4]),
    Done,
    Cancel,
    Timeout,
}

#[derive(Default)]
pub struct Progress {
    seen_maximized: bool,
    corrections: u8,
    last_correction: Option<Duration>,
}
impl Progress {
    pub fn poll(
        &mut self,
        elapsed: Duration,
        maximized: bool,
        interacting: bool,
        correction: Option<[i32; 4]>,
    ) -> Step {
        if interacting || (!maximized && self.seen_maximized) {
            return Step::Cancel;
        }
        if elapsed >= Duration::from_secs(2) {
            return Step::Timeout;
        }
        if !maximized {
            return Step::Wait;
        }
        self.seen_maximized = true;
        if self
            .last_correction
            .is_some_and(|t| elapsed.saturating_sub(t) < Duration::from_millis(200))
        {
            return Step::Wait;
        }
        match correction {
            Some(target) if self.corrections < 2 => {
                self.corrections += 1;
                self.last_correction = Some(elapsed);
                Step::Correct(target)
            }
            Some(_) => Step::Timeout,
            None if elapsed >= Duration::from_millis(700) => Step::Done,
            None => Step::Wait,
        }
    }
}

/// Fit only an overflowing maximized visible frame. Preserve the source's native
/// invisible border rather than treating GetWindowRect's resize margins as content.
pub fn correction(outer: [i32; 4], visible: [i32; 4], work: [i32; 4]) -> Option<[i32; 4]> {
    if [outer, visible, work]
        .iter()
        .any(|r| r[2] <= r[0] || r[3] <= r[1])
    {
        return None;
    }
    let overflow = visible[0] < work[0].saturating_sub(2)
        || visible[1] < work[1].saturating_sub(2)
        || visible[2] > work[2].saturating_add(2)
        || visible[3] > work[3].saturating_add(2);
    overflow.then(|| {
        std::array::from_fn(|i| work[i].saturating_add(outer[i].saturating_sub(visible[i])))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    #[test]
    fn first_activation_waits_for_async_restore_then_corrects_overflow() {
        let mut p = Progress::default();
        assert_eq!(p.poll(ms(100), false, false, None), Step::Wait);
        assert_eq!(
            p.poll(ms(200), true, false, Some([260, 0, 1920, 1040])),
            Step::Correct([260, 0, 1920, 1040])
        );
        assert_eq!(p.poll(ms(300), true, false, None), Step::Wait);
        assert_eq!(p.poll(ms(700), true, false, None), Step::Done);
    }
    #[test]
    fn repeated_activation_of_correctly_sized_window_never_moves_it() {
        let mut p = Progress::default();
        assert_eq!(p.poll(ms(100), true, false, None), Step::Wait);
        assert_eq!(p.poll(ms(700), true, false, None), Step::Done);
    }
    #[test]
    fn delayed_app_resize_is_checked_even_after_initially_correct_bounds() {
        let mut p = Progress::default();
        assert_eq!(p.poll(ms(100), true, false, None), Step::Wait);
        assert_eq!(
            p.poll(ms(500), true, false, Some([0, 0, 1, 1])),
            Step::Correct([0, 0, 1, 1])
        );
    }
    #[test]
    fn user_restore_or_interactive_move_cancels_without_correction() {
        let mut p = Progress::default();
        p.poll(ms(100), true, false, None);
        assert_eq!(p.poll(ms(200), false, false, Some([0; 4])), Step::Cancel);
        assert_eq!(
            Progress::default().poll(ms(100), true, true, Some([0; 4])),
            Step::Cancel
        );
    }
    #[test]
    fn unresponsive_or_noncompliant_sources_are_bounded() {
        let mut p = Progress::default();
        assert_eq!(p.poll(ms(2000), false, false, None), Step::Timeout);
        let mut p = Progress::default();
        assert!(matches!(
            p.poll(ms(100), true, false, Some([0; 4])),
            Step::Correct(_)
        ));
        assert_eq!(p.poll(ms(200), true, false, Some([0; 4])), Step::Wait);
        assert!(matches!(
            p.poll(ms(400), true, false, Some([0; 4])),
            Step::Correct(_)
        ));
        assert_eq!(p.poll(ms(700), true, false, Some([0; 4])), Step::Timeout);
    }
    #[test]
    fn fits_left_right_taskbar_and_negative_origin_work_areas_preserving_borders() {
        for work in [
            [260, 0, 1920, 1040],
            [0, 0, 1660, 1040],
            [-2300, -1600, -100, -40],
        ] {
            let visible = [work[0] - 260, work[1], work[2], work[3] + 40];
            let outer = [
                visible[0] - 8,
                visible[1] - 8,
                visible[2] + 8,
                visible[3] + 8,
            ];
            assert_eq!(
                correction(outer, visible, work),
                Some([work[0] - 8, work[1] - 8, work[2] + 8, work[3] + 8])
            );
            let fit = [work[0] - 8, work[1] - 8, work[2] + 8, work[3] + 8];
            assert_eq!(correction(fit, work, work), None);
        }
    }
    #[test]
    fn invalid_and_within_tolerance_frames_are_left_alone() {
        assert_eq!(correction([0; 4], [0; 4], [0, 0, 1920, 1080]), None);
        assert_eq!(
            correction(
                [-8, -8, 1928, 1048],
                [-1, -1, 1921, 1041],
                [0, 0, 1920, 1040]
            ),
            None
        );
    }
}
