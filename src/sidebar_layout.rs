//! Pure sidebar layout and app-bounds fitting; source placement never changes.
use crate::spatial_model::{self, Member, Rect, Scene};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Previews,
    Icons,
}
pub const PREVIEW_WIDTH: i32 = 260;
pub const RAIL_WIDTH: i32 = 72;
/// Reserve the same preview gutter whether Windows currently draws a scrollbar or not.
pub fn content_width(mode: Mode, outer: i32, client: i32, gutter: i32) -> i32 {
    if mode == Mode::Previews {
        client.min(outer.saturating_sub(gutter.max(0))).max(1)
    } else {
        client.max(1)
    }
}
#[cfg(test)]
mod scrollbar_tests {
    use super::*;
    #[test]
    fn scrollbar_threshold_does_not_change_preview_width_or_tile_height() {
        for dpi in [96, 120, 144, 192, 216, 240] {
            for logical in [108, 156, 260, 480] {
                let outer = (logical as f64 * dpi as f64 / 96.).round() as i32;
                let gutter = (17. * dpi as f64 / 96.).round() as i32;
                let no_scroll = content_width(Mode::Previews, outer, outer, gutter);
                let scroll = content_width(Mode::Previews, outer, outer - gutter, gutter);
                assert_eq!(no_scroll, scroll);
                let dip = |w: i32| (w as f64 * 96. / dpi as f64).round() as i32;
                assert_eq!(
                    metrics(Mode::Previews, dip(no_scroll)).step,
                    metrics(Mode::Previews, dip(scroll)).step
                );
            }
        }
        assert_eq!(content_width(Mode::Icons, 72, 72, 17), 72);
        assert_eq!(content_width(Mode::Previews, 1, 1, 17), 1);
    }
}

/// Hysteresis avoids repeated mode changes around one drag position.
pub fn resized_mode(mode: Mode, width: i32) -> Mode {
    match mode {
        Mode::Previews if width <= 100 => Mode::Icons,
        Mode::Icons if width >= 108 => Mode::Previews,
        _ => mode,
    }
}
pub struct AddAllLayout {
    pub short: bool,
    pub rect: Rect,
    pub show_counts: bool,
}
/// Header rows stay fixed when the compact action replaces the count line.
pub fn add_all_layout(mode: Mode, width: i32) -> AddAllLayout {
    if mode == Mode::Icons {
        AddAllLayout {
            short: true,
            rect: [2, 44, (width - 2).min(54), 72],
            show_counts: false,
        }
    } else if width < 240 {
        AddAllLayout {
            short: true,
            rect: [6, 44, (width - 44).min(136), 72],
            show_counts: false,
        }
    } else {
        AddAllLayout {
            short: false,
            rect: [width - 140, 10, width - 10, 38],
            show_counts: true,
        }
    }
}
pub struct NewGroupLayout {
    pub rect: Rect,
    pub icon_only: bool,
}
pub fn new_group_layout(mode: Mode, width: i32) -> NewGroupLayout {
    if mode == Mode::Icons {
        NewGroupLayout {
            rect: [2, 76, (width / 2) - 2, 104],
            icon_only: true,
        }
    } else if width >= 320 {
        NewGroupLayout {
            rect: [72, 10, 156, 38],
            icon_only: false,
        }
    } else if width < 240 {
        NewGroupLayout {
            rect: [68, 10, (width - 6).min(156), 38],
            icon_only: width < 156,
        }
    } else {
        NewGroupLayout {
            rect: [68, 10, 96, 38],
            icon_only: true,
        }
    }
}
pub fn view_desktop_layout(mode: Mode, width: i32) -> Rect {
    if mode == Mode::Icons {
        [width / 2 + 2, 76, width - 2, 104]
    } else {
        [width - 38, 44, width - 6, 72]
    }
}
pub struct Metrics {
    pub header: i32,
    pub step: i32,
    pub body: i32,
}
pub fn metrics(mode: Mode, width: i32) -> Metrics {
    if mode == Mode::Icons {
        Metrics {
            header: 116,
            step: 64,
            body: 58,
        }
    } else {
        let preview = ((width - 32).max(1) * 9 / 16).clamp(72, 240);
        Metrics {
            header: 76,
            step: preview + 50,
            body: preview + 44,
        }
    }
}
pub fn fit_app(members: &[Member], canvas: Rect) -> Scene {
    let bounds = members
        .iter()
        .filter(|m| m.frame[2] > m.frame[0] && m.frame[3] > m.frame[1])
        .fold(None, |bounds: Option<Rect>, m| {
            Some(match bounds {
                None => m.frame,
                Some(a) => [
                    a[0].min(m.frame[0]),
                    a[1].min(m.frame[1]),
                    a[2].max(m.frame[2]),
                    a[3].max(m.frame[3]),
                ],
            })
        });
    let Some(mut bounds) = bounds else {
        return Scene {
            monitors: vec![],
            windows: vec![],
        };
    };
    let pad = ((bounds[2] - bounds[0]).max(bounds[3] - bounds[1]) / 40).max(1);
    bounds = [
        bounds[0] - pad,
        bounds[1] - pad,
        bounds[2] + pad,
        bounds[3] + pad,
    ];
    let mut scene = spatial_model::arrange(&[bounds], members, canvas, false);
    scene.monitors.clear();
    scene
}
#[cfg(test)]
mod tests {
    use super::*;
    fn member(id: u64, r: Rect) -> Member {
        Member {
            app_rule: None,
            closed: false,
            handle: id,
            token: id,
            title: String::new(),
            frame: r,
            focused: false,
            ready: true,
        }
    }
    #[test]
    fn fitting_discards_unused_desktop_space_but_preserves_relative_window_positions() {
        let m = [
            member(1, [1500, 700, 2300, 1300]),
            member(2, [1700, 800, 2500, 1400]),
        ];
        let before = m[0].frame;
        let s = fit_app(&m, [0, 0, 300, 210]);
        assert!(s.monitors.is_empty());
        assert!(s.windows[0].1[0] < 20);
        assert!(s.windows[1].1[0] > s.windows[0].1[0]);
        assert!(s.windows[1].1[1] > s.windows[0].1[1]);
        assert_eq!(m[0].frame, before);
    }
    #[test]
    fn compact_action_replaces_counts_without_moving_the_first_preview() {
        let header = metrics(Mode::Previews, 260).header;
        for width in [91, 108, 160, 220, 239, 240, 320] {
            let all = add_all_layout(Mode::Previews, width);
            assert_eq!(metrics(Mode::Previews, width).header, header);
            assert!(
                all.rect[0] >= 0
                    && all.rect[2] <= width
                    && all.rect[1] >= 0
                    && all.rect[3] <= header
            );
            assert!(all.rect[2] > all.rect[0]);
            assert_eq!(all.show_counts, !all.short);
            if all.short {
                assert_eq!([all.rect[1], all.rect[3]], [44, 72]);
            }
        }
        let rail = add_all_layout(Mode::Icons, 55);
        assert_eq!([rail.rect[1], rail.rect[3]], [44, 72]);
        assert!(rail.short && !rail.show_counts);
    }
    #[test]
    fn drag_thresholds_do_not_flicker_and_are_independent_of_display_scale() {
        for scale in [1., 1.5, 2.25, 3.] {
            let dip = |width: f64| ((width * scale) / scale).round() as i32;
            assert_eq!(resized_mode(Mode::Previews, dip(100.)), Mode::Icons);
            assert_eq!(resized_mode(Mode::Icons, dip(104.)), Mode::Icons);
            assert_eq!(resized_mode(Mode::Icons, dip(108.)), Mode::Previews);
            assert_eq!(resized_mode(Mode::Previews, dip(120.)), Mode::Previews);
        }
    }
    #[test]
    fn desktop_action_fits_both_fixed_headers_without_overlapping_other_actions() {
        for mode in [Mode::Icons, Mode::Previews] {
            for width in [72, 101, 108, 156, 180, 239, 240, 260, 320, 480, 1024] {
                if mode == Mode::Previews && width < 101 {
                    continue;
                }
                let desktop = view_desktop_layout(mode, width);
                assert!(desktop[0] >= 0 && desktop[2] <= width && desktop[2] - desktop[0] >= 28);
                assert!(desktop[1] >= 0 && desktop[3] <= metrics(mode, width).header);
                for other in [
                    add_all_layout(mode, width).rect,
                    new_group_layout(mode, width).rect,
                ] {
                    let overlap = spatial_model::intersection(desktop, other);
                    assert!(
                        overlap[2] <= overlap[0] || overlap[3] <= overlap[1],
                        "{mode:?} width={width}"
                    );
                }
                assert_eq!(
                    metrics(mode, width).header,
                    if mode == Mode::Icons { 116 } else { 76 }
                );
            }
        }
    }
    #[test]
    fn new_group_action_fits_without_overlapping_add_all() {
        for mode in [Mode::Icons, Mode::Previews] {
            for width in [72, 108, 156, 239, 240, 260, 320, 480] {
                if mode == Mode::Previews && width < 108 {
                    continue;
                }
                let new = new_group_layout(mode, width);
                let all = add_all_layout(mode, width);
                assert!(new.rect[0] >= 0 && new.rect[2] <= width && new.rect[2] > new.rect[0]);
                assert!(new.rect[3] <= metrics(mode, width).header);
                let overlap = spatial_model::intersection(new.rect, all.rect);
                assert!(overlap[2] <= overlap[0] || overlap[3] <= overlap[1]);
            }
        }
    }
    #[test]
    fn wider_preview_rows_grow_and_rail_rows_stay_compact() {
        assert!(metrics(Mode::Previews, 480).body > metrics(Mode::Previews, 260).body);
        assert_eq!(
            metrics(Mode::Icons, 72).step,
            metrics(Mode::Icons, 480).step
        );
        assert!(metrics(Mode::Icons, 72).step < metrics(Mode::Previews, 260).step);
        assert!(fit_app(&[], [0, 0, 100, 100]).windows.is_empty());
    }
}

#[cfg(test)]
mod fitting_regressions {
    use super::*;
    #[test]
    fn fitting_handles_negative_monitors_keeps_aspect_and_topmost_hit_order() {
        let members = [
            Member {
                app_rule: None,
                closed: false,
                handle: 1,
                token: 1,
                title: String::new(),
                frame: [-1900, -800, -1100, -400],
                focused: false,
                ready: true,
            },
            Member {
                app_rule: None,
                closed: false,
                handle: 2,
                token: 2,
                title: String::new(),
                frame: [-1900, -800, -1100, -400],
                focused: true,
                ready: true,
            },
        ];
        let scene = fit_app(&members, [0, 0, 400, 220]);
        let rect = scene.windows[0].1;
        assert!(rect[0] >= 0 && rect[1] >= 0 && rect[2] <= 400 && rect[3] <= 220);
        assert!(((rect[2] - rect[0]) - 2 * (rect[3] - rect[1])).abs() <= 2);
        assert_eq!(
            spatial_model::hit(
                &scene.windows,
                (rect[0] + rect[2]) / 2,
                (rect[1] + rect[3]) / 2
            ),
            Some(2)
        );
    }
}
