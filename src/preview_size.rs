//! Independent persisted overlay footprints, relative to the existing DPI-scaled defaults.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hover_percent: u16,
    pub flyout_percent: u16,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            hover_percent: 100,
            flyout_percent: 100,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hover,
    Flyout,
}
impl Settings {
    pub fn validate(self) -> Result<(), String> {
        validate_percent(self.hover_percent)?;
        validate_percent(self.flyout_percent)
    }
    pub fn get(self, kind: Kind) -> u16 {
        match kind {
            Kind::Hover => self.hover_percent,
            Kind::Flyout => self.flyout_percent,
        }
    }
    pub fn set(&mut self, kind: Kind, percent: u16) -> Result<(), String> {
        validate_percent(percent)?;
        match kind {
            Kind::Hover => self.hover_percent = percent,
            Kind::Flyout => self.flyout_percent = percent,
        };
        Ok(())
    }
}
pub fn validate_percent(percent: u16) -> Result<(), String> {
    if (50..=200).contains(&percent) {
        Ok(())
    } else {
        Err("Enter a whole percentage from 50 to 200".into())
    }
}
pub fn parse(value: &str) -> Result<u16, String> {
    let percent = value
        .trim()
        .trim_end_matches('%')
        .trim()
        .parse::<u16>()
        .map_err(|_| "Enter a whole percentage from 50 to 200".to_string())?;
    validate_percent(percent)?;
    Ok(percent)
}
pub fn preferred(kind: Kind, percent: u16, dpi: u32) -> (i32, i32) {
    let (w, h) = match kind {
        Kind::Hover => (760., 520.),
        Kind::Flyout => (900., 640.),
    };
    let factor = dpi.max(96) as f64 / 96. * percent.clamp(50, 200) as f64 / 100.;
    ((w * factor).round() as i32, (h * factor).round() as i32)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_independent_changes_preserve_standard_sizes() {
        let mut s = Settings::default();
        assert_eq!(preferred(Kind::Hover, s.get(Kind::Hover), 96), (760, 520));
        assert_eq!(preferred(Kind::Flyout, s.get(Kind::Flyout), 96), (900, 640));
        s.set(Kind::Hover, 150).unwrap();
        assert_eq!(s.get(Kind::Flyout), 100);
        s.set(Kind::Flyout, 75).unwrap();
        assert_eq!(s.get(Kind::Hover), 150);
        assert_eq!(preferred(Kind::Hover, 150, 96), (1140, 780));
        assert_eq!(preferred(Kind::Flyout, 75, 96), (675, 480));
    }
    #[test]
    fn sizing_fits_each_work_area_at_multiple_scales_and_sides() {
        for dpi in [96, 120, 144, 192, 216, 240, 288] {
            for work in [[0, 0, 1024, 720], [0, 0, 2560, 1560], [-1920, -200, 0, 880]] {
                for kind in [Kind::Hover, Kind::Flyout] {
                    for percent in [50, 75, 100, 125, 150, 200] {
                        for anchor in [
                            [work[0], work[1], work[0] + 200, work[1] + 120],
                            [work[2] - 200, work[1], work[2], work[1] + 120],
                        ] {
                            let r = crate::spatial_model::flyout_bounds(
                                anchor,
                                work,
                                preferred(kind, percent, dpi),
                                (8. * dpi as f64 / 96.).round() as i32,
                            );
                            assert!(
                                r[0] >= work[0]
                                    && r[1] >= work[1]
                                    && r[2] <= work[2]
                                    && r[3] <= work[3]
                            );
                            assert!(r[2] > r[0] && r[3] > r[1]);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn old_preferences_default_and_invalid_changes_do_not_mutate_settings() {
        let mut s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        for value in ["49", "201", "1.5", "-1", "nonsense", ""] {
            assert!(parse(value).is_err());
        }
        assert_eq!(parse(" 125% ").unwrap(), 125);
        assert!(s.set(Kind::Hover, 0).is_err());
        assert_eq!(s, Settings::default());
    }
}
