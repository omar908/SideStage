//! Auto-hide timing policy; no source movement or global input hooks.
#[derive(Default)]
pub struct State {
    pub enabled: bool,
    pub hidden: bool,
    outside_since: Option<u64>,
}
/// Logical hover width, rounded only at the physical-pixel boundary.
pub const EDGE_WIDTH: f64 = 1.5;
pub fn edge_pixels(scale: f64) -> i32 {
    (EDGE_WIDTH * scale).round().max(1.) as i32
}
pub const HIDE_DELAY_MS: u64 = 650;
impl State {
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.hidden = false;
        self.outside_since = None;
    }
    pub fn hold_open(&mut self) {
        self.outside_since = None;
    }
    pub fn update(&mut self, now: u64, inside: bool, held: bool) -> Option<bool> {
        if !self.enabled {
            return None;
        }
        let next = if self.hidden {
            !inside
        } else if inside || held {
            self.outside_since = None;
            false
        } else {
            let since = *self.outside_since.get_or_insert(now);
            now.saturating_sub(since) >= HIDE_DELAY_MS
        };
        if next == self.hidden {
            None
        } else {
            self.hidden = next;
            self.outside_since = None;
            Some(next)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_width_target_rounds_at_the_display_boundary_and_keeps_a_pixel() {
        for (scale, pixels) in [(1., 2), (1.25, 2), (1.5, 2), (2., 3), (2.25, 3), (3., 5)] {
            assert_eq!(edge_pixels(scale), pixels);
        }
        assert_eq!(edge_pixels(0.1), 1);
        assert_eq!(HIDE_DELAY_MS, 650);
    }
    #[test]
    fn hides_after_delay_and_reveals_at_edge() {
        let mut s = State::default();
        s.set_enabled(true);
        assert_eq!(s.update(0, false, false), None);
        assert_eq!(s.update(649, false, false), None);
        assert_eq!(s.update(650, false, false), Some(true));
        assert_eq!(s.update(700, false, false), None);
        assert_eq!(s.update(710, true, false), Some(false));
    }
    #[test]
    fn menu_flyout_and_resize_hold_open_and_reset_the_delay() {
        let mut s = State::default();
        s.set_enabled(true);
        s.update(0, false, false);
        s.update(600, false, true);
        assert_eq!(s.update(900, false, false), None);
        assert_eq!(s.update(1549, false, false), None);
        assert_eq!(s.update(1550, false, false), Some(true));
        s.set_enabled(false);
        assert!(!s.hidden);
        assert_eq!(s.update(5000, false, false), None);
    }
}
