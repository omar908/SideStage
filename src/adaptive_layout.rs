//! Relative snapped geometry. Free window rectangles never enter this model.
use serde::{Deserialize, Serialize};
pub type Rect = [i32; 4];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub monitor: Rect,
    pub work: Rect,
    pub visible: Rect,
    pub insets: Rect,
}
fn valid(r: Rect) -> bool {
    r[2] > r[0] && r[3] > r[1]
}
fn close(a: Rect, b: Rect, tolerance: i32) -> bool {
    a.iter()
        .zip(b)
        .all(|(a, b)| (*a as i64 - b as i64).abs() <= tolerance as i64)
}
impl Region {
    pub fn detect(
        normal: Rect,
        outer: Rect,
        mut visible: Rect,
        work: Rect,
        monitor: Rect,
        tolerance: i32,
    ) -> Option<Self> {
        if !valid(normal)
            || !valid(outer)
            || !valid(visible)
            || !valid(work)
            || close(normal, outer, tolerance)
        {
            return None;
        }
        if visible[0] < work[0] - tolerance
            || visible[1] < work[1] - tolerance
            || visible[2] > work[2] + tolerance
            || visible[3] > work[3] + tolerance
        {
            return None;
        }
        let mut anchors = 0;
        for i in 0..4 {
            if (visible[i] as i64 - work[i] as i64).abs() <= tolerance as i64 {
                visible[i] = work[i];
                anchors += 1;
            }
        }
        if anchors < 2 || close(visible, work, tolerance) {
            return None;
        }
        Some(Self {
            monitor,
            work,
            visible,
            insets: std::array::from_fn(|i| outer[i] - visible[i]),
        })
    }
    pub fn frame(&self, work: Rect) -> Option<Rect> {
        if !valid(self.work) || !valid(work) || !valid(self.visible) || !valid(self.monitor) {
            return None;
        }
        let result = std::array::from_fn(|i| {
            let axis = i % 2;
            let old_length = self.work[axis + 2] as f64 - self.work[axis] as f64;
            let new_length = work[axis + 2] as f64 - work[axis] as f64;
            ((work[axis] as f64
                + (self.visible[i] as f64 - self.work[axis] as f64) * new_length / old_length)
                .round() as i32)
                .saturating_add(self.insets[i].clamp(-128, 128))
        });
        valid(result).then_some(result)
    }
    pub fn matches(&self, frame: Rect, work: Rect, tolerance: i32) -> bool {
        self.frame(work)
            .is_some_and(|expected| close(expected, frame, tolerance))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_corner_third_and_custom_split_zones_reflow_across_dpi_and_docking_sides() {
        for scale in [1., 1.25, 1.5, 2., 2.25] {
            for origin in [-2560, 0, 2560] {
                let px = |v: f64| (v * scale).round() as i32;
                let monitor = [origin, -px(160.), origin + px(1600.), px(840.)];
                let before = [
                    origin + px(200.),
                    monitor[1],
                    monitor[2],
                    monitor[3] - px(40.),
                ];
                let normal = [origin + px(300.), px(100.), origin + px(900.), px(600.)];
                for zone in [
                    [0., 0., 0.5, 1.],
                    [0.5, 0., 1., 1.],
                    [0., 0., 0.5, 0.5],
                    [0.5, 0., 1., 0.5],
                    [0., 0.5, 0.5, 1.],
                    [0.5, 0.5, 1., 1.],
                    [0., 0., 1. / 3., 1.],
                    [1. / 3., 0., 2. / 3., 1.],
                    [2. / 3., 0., 1., 1.],
                    [0., 0., 0.37, 1.],
                    [0.37, 0., 1., 1.],
                ] {
                    let visible: Rect = std::array::from_fn(|i| {
                        let a = i % 2;
                        before[a] + ((before[a + 2] - before[a]) as f64 * zone[i]).round() as i32
                    });
                    let insets = [-px(8.), 0, px(8.), px(8.)];
                    let outer = std::array::from_fn(|i| visible[i] + insets[i]);
                    let region =
                        Region::detect(normal, outer, visible, before, monitor, px(6.)).unwrap();
                    for width in [72., 108., 180., 260., 420.] {
                        for left in [true, false] {
                            let after = if left {
                                [monitor[0] + px(width), before[1], monitor[2], before[3]]
                            } else {
                                [monitor[0], before[1], monitor[2] - px(width), before[3]]
                            };
                            let actual = region.frame(after).unwrap();
                            let expected: Rect = std::array::from_fn(|i| {
                                let a = i % 2;
                                after[a]
                                    + ((after[a + 2] - after[a]) as f64 * zone[i]).round() as i32
                                    + insets[i]
                            });
                            for i in 0..4 {
                                assert!(
                                    (actual[i] - expected[i]).abs() <= 1,
                                    "{scale} {zone:?} {actual:?} {expected:?}"
                                );
                            }
                            assert_eq!(region.frame(before), Some(outer));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn freely_positioned_and_manually_edge_aligned_rectangles_are_not_snap_regions() {
        let work = [200, 0, 1600, 960];
        for free in [
            [350, 100, 1000, 700],
            [200, 0, 900, 960],
            [900, 480, 1600, 960],
        ] {
            assert!(Region::detect(free, free, free, work, [0, 0, 1600, 1000], 6).is_none());
        }
        // Different normal geometry is insufficient when the displayed frame floats freely.
        assert!(Region::detect(
            [0, 0, 800, 600],
            [400, 100, 1000, 700],
            [400, 100, 1000, 700],
            work,
            [0, 0, 1600, 1000],
            6
        )
        .is_none());
    }
    #[test]
    fn region_intent_survives_roundtrips_without_drift_but_user_moves_invalidate_it() {
        let r = Region::detect(
            [300, 100, 1000, 700],
            [200, 0, 900, 960],
            [200, 0, 900, 960],
            [200, 0, 1600, 960],
            [0, 0, 1600, 1000],
            6,
        )
        .unwrap();
        let reloaded: Region = serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        for _ in 0..100 {
            let changed = [333, 0, 1600, 960];
            assert!(reloaded.matches(reloaded.frame(changed).unwrap(), changed, 2));
            assert_eq!(reloaded.frame(r.work), Some([200, 0, 900, 960]));
        }
        assert!(!reloaded.matches([500, 100, 1200, 800], r.work, 2));
    }
    #[test]
    fn invalid_or_collapsed_regions_are_declined() {
        let r = Region {
            monitor: [0, 0, 1600, 1000],
            work: [200, 0, 200, 960],
            visible: [200, 0, 900, 960],
            insets: [0; 4],
        };
        assert!(r.frame([300, 0, 1600, 960]).is_none());
        assert!(Region::detect(
            [0, 0, 800, 600],
            [0, 0, 800, 600],
            [0, 0, 800, 600],
            [0; 4],
            [0; 4],
            6
        )
        .is_none());
    }
}
