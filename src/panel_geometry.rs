//! Shared docking-edge geometry and DPI-aware hover target policy.
use crate::spatial_model::Rect;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", content = "logical_pixels", rename_all = "snake_case")]
pub enum Target {
    VisiblePixel,
    #[default]
    Narrow,
    Standard,
    Wide,
    Custom(f64),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub side: Side,
    pub target: Target,
}
impl Side {
    pub fn strip(self, mut r: Rect, width: i32) -> Rect {
        match self {
            Self::Left => r[2] = r[0] + width,
            Self::Right => r[0] = r[2] - width,
        };
        r
    }
    pub fn resize_hit(self, r: Rect, x: i32, y: i32, thickness: i32) -> bool {
        y >= r[1]
            && y < r[3]
            && match self {
                Self::Left => x >= r[2] - thickness && x < r[2],
                Self::Right => x >= r[0] && x < r[0] + thickness,
            }
    }
    pub fn local_x(self, x: i32, width: i32) -> i32 {
        if self == Self::Right {
            width - x
        } else {
            x
        }
    }
}
impl Target {
    pub fn logical(self) -> f64 {
        match self {
            Self::VisiblePixel => 1.,
            Self::Narrow => 1.5,
            Self::Standard => 3.,
            Self::Wide => 6.,
            Self::Custom(v) => v,
        }
    }
    pub fn pixels(self, scale: f64) -> i32 {
        if self == Self::VisiblePixel {
            1
        } else {
            (self.logical() * scale).round().max(1.) as i32
        }
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        let v = text
            .trim()
            .parse::<f64>()
            .map_err(|_| "Enter a number from 0.5 to 32 logical pixels.".to_string())?;
        if !v.is_finite() || !(0.5..=32.).contains(&v) {
            return Err("Enter a number from 0.5 to 32 logical pixels.".into());
        }
        Ok(Self::Custom(v))
    }
}
#[cfg(windows)]
pub const SIDE_PROPERTY: windows_sys::core::PCWSTR =
    windows_sys::core::w!("StageManager.RightDock");
#[cfg(windows)]
impl Side {
    pub unsafe fn from_window(h: windows_sys::Win32::Foundation::HWND) -> Self {
        if windows_sys::Win32::UI::WindowsAndMessaging::GetPropW(h, SIDE_PROPERTY).is_null() {
            Self::Left
        } else {
            Self::Right
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_physical_pixel_preset_are_stable_across_scaling() {
        let opts = Options::default();
        assert_eq!(opts.side, Side::Left);
        assert_eq!(opts.target, Target::Narrow);
        for scale in [1., 1.25, 1.5, 2., 2.25, 3.] {
            assert_eq!(Target::VisiblePixel.pixels(scale), 1);
            assert!(Target::Wide.pixels(scale) >= Target::Standard.pixels(scale));
            assert!(Target::Standard.pixels(scale) >= Target::Narrow.pixels(scale));
        }
        assert_eq!(Target::Custom(2.5).pixels(2.25), 6);
    }
    #[test]
    fn custom_target_rejects_nonfinite_invalid_and_excessive_values() {
        for text in ["", "abc", "NaN", "inf", "-1", "0", "0.49", "32.1"] {
            assert!(Target::parse(text).is_err(), "{text}");
        }
        for text in ["0.5", " 1.5 ", "6", "32"] {
            assert!(Target::parse(text).is_ok());
        }
    }
    #[test]
    fn reserved_edge_and_overlay_stay_anchored_to_the_selected_side() {
        for world in [
            [0, 0, 1920, 1080],
            [-2560, -200, 0, 1400],
            [1920, 0, 4480, 1600],
        ] {
            for side in [Side::Left, Side::Right] {
                for scale in [1., 1.5, 2.25] {
                    let width = (260. * scale) as i32;
                    let edge = Target::Narrow.pixels(scale);
                    let reserved = side.strip(world, edge);
                    let shown = side.strip(reserved, width);
                    let hidden = side.strip(reserved, edge);
                    assert_eq!(shown[2] - shown[0], width);
                    assert_eq!(hidden, reserved);
                    if side == Side::Left {
                        assert_eq!(shown[0], world[0]);
                    } else {
                        assert_eq!(shown[2], world[2]);
                    }
                    let line = side.strip(hidden, 1);
                    assert_eq!(line[2] - line[0], 1);
                }
            }
        }
    }
    #[test]
    fn every_preset_reveals_from_the_full_strip_with_a_fixed_one_pixel_hint_on_both_sides() {
        use crate::{auto_hide::State, spatial_model::contains};
        for world in [[0, 0, 1920, 1080], [-2560, -200, 0, 1400]] {
            for side in [Side::Left, Side::Right] {
                for scale in [1., 2.25] {
                    for target in [
                        Target::VisiblePixel,
                        Target::Narrow,
                        Target::Standard,
                        Target::Wide,
                        Target::Custom(12.),
                    ] {
                        let reservation = side.strip(world, target.pixels(scale));
                        let visible = side.strip(reservation, 1);
                        assert_eq!(visible[2] - visible[0], 1);
                        assert_eq!(reservation[2] - reservation[0], target.pixels(scale));
                        // Approach from the desktop: the target's inner edge must
                        // reveal even when it lies beyond the painted HWND.
                        let x = if side == Side::Left {
                            reservation[2] - 1
                        } else {
                            reservation[0]
                        };
                        let mut state = State::default();
                        state.set_enabled(true);
                        state.hidden = true;
                        assert_eq!(
                            state.update(100, contains(reservation, x, 20), false),
                            Some(false)
                        );
                        if target.pixels(scale) > 1 {
                            assert!(!contains(visible, x, 20));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn resize_handles_point_inward_and_mirrored_icon_coordinates_reverse() {
        let r = [100, 0, 172, 900];
        assert!(Side::Right.resize_hit(r, 100, 100, 6));
        assert!(!Side::Right.resize_hit(r, 171, 100, 6));
        assert!(Side::Left.resize_hit(r, 171, 100, 6));
        assert!(!Side::Left.resize_hit(r, 100, 100, 6));
        assert!(!Side::Left.resize_hit(r, 171, 900, 6));
        assert!(Side::Left.local_x(9, 18) < Side::Left.local_x(16, 18));
        assert!(Side::Right.local_x(9, 18) > Side::Right.local_x(16, 18));
    }
}
