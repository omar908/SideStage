//! Pure desktop-to-preview geometry, including negative monitor origins.
pub type Rect = [i32; 4];
#[derive(Clone)]
pub struct Member {
    /// App-wide membership; None means an exact saved window.
    pub app_rule: Option<String>,
    /// True only after the saved source lifetime ends.
    pub closed: bool,
    pub handle: u64,
    pub token: u64,
    pub title: String,
    pub frame: Rect,
    pub focused: bool,
    pub ready: bool,
}
impl Member {
    pub fn available(&self) -> bool {
        self.token != 0
    }
}
pub struct Scene {
    pub monitors: Vec<Rect>,
    pub windows: Vec<(u64, Rect)>,
}
pub fn contains(r: Rect, x: i32, y: i32) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}
pub fn intersection(a: Rect, b: Rect) -> Rect {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}
fn area(r: Rect) -> i64 {
    (r[2] - r[0]).max(0) as i64 * (r[3] - r[1]).max(0) as i64
}
pub fn hit(windows: &[(u64, Rect)], x: i32, y: i32) -> Option<u64> {
    windows
        .iter()
        .rev()
        .find(|(_, r)| contains(*r, x, y))
        .map(|(h, _)| *h)
}
/// Sidebar headers/empty space open the app; only visible preview pixels target a member.
#[derive(Debug, PartialEq, Eq)]
pub enum SidebarTarget {
    App,
    Window(u64),
}
pub fn sidebar_hit(
    area: Rect,
    canvas: Rect,
    viewport: Rect,
    windows: &[(u64, Rect)],
    x: i32,
    y: i32,
) -> Option<SidebarTarget> {
    if !contains(area, x, y) || !contains(viewport, x, y) {
        return None;
    }
    if contains(canvas, x, y) {
        if let Some(handle) = hit(windows, x, y) {
            return Some(SidebarTarget::Window(handle));
        }
    }
    Some(SidebarTarget::App)
}
pub fn arrange(monitors: &[Rect], members: &[Member], canvas: Rect, spread: bool) -> Scene {
    let fallback = [[0, 0, 1920, 1080]];
    let monitors = if monitors.is_empty() {
        &fallback[..]
    } else {
        monitors
    };
    let world = monitors.iter().fold(monitors[0], |a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    });
    let scale = ((canvas[2] - canvas[0]).max(1) as f64 / (world[2] - world[0]).max(1) as f64)
        .min((canvas[3] - canvas[1]).max(1) as f64 / (world[3] - world[1]).max(1) as f64);
    let left = canvas[0] as f64
        + ((canvas[2] - canvas[0]) as f64 - (world[2] - world[0]) as f64 * scale) / 2.;
    let top = canvas[1] as f64
        + ((canvas[3] - canvas[1]) as f64 - (world[3] - world[1]) as f64 * scale) / 2.;
    let map = |r: Rect| {
        [
            (left + (r[0] - world[0]) as f64 * scale).round() as i32,
            (top + (r[1] - world[1]) as f64 * scale).round() as i32,
            (left + (r[2] - world[0]) as f64 * scale).round() as i32,
            (top + (r[3] - world[1]) as f64 * scale).round() as i32,
        ]
    };
    let mapped = monitors.iter().map(|r| map(*r)).collect::<Vec<_>>();
    let mut windows = Vec::new();
    if !spread {
        windows = members.iter().map(|m| (m.handle, map(m.frame))).collect();
    } else {
        for (i, monitor) in monitors.iter().enumerate() {
            let mut subset = members
                .iter()
                .filter(|m| {
                    let best = monitors
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, r)| area(intersection(m.frame, **r)))
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    best == i
                })
                .collect::<Vec<_>>();
            // Grid slots follow enrollment identity, independently of hover/z-order.
            subset.sort_by_key(|m| m.token);
            if subset.is_empty() {
                continue;
            }
            let r = mapped[i];
            let cols = ((subset.len() as f64
                * ((monitor[2] - monitor[0]).max(1) as f64
                    / (monitor[3] - monitor[1]).max(1) as f64))
                .sqrt()
                .ceil() as usize)
                .clamp(1, subset.len());
            let rows = subset.len().div_ceil(cols);
            for (n, m) in subset.iter().enumerate() {
                let x = n % cols;
                let y = n / cols;
                let cell = [
                    r[0] + (r[2] - r[0]) * x as i32 / cols as i32 + 4,
                    r[1] + (r[3] - r[1]) * y as i32 / rows as i32 + 4,
                    r[0] + (r[2] - r[0]) * (x + 1) as i32 / cols as i32 - 4,
                    r[1] + (r[3] - r[1]) * (y + 1) as i32 / rows as i32 - 4,
                ];
                let fit = crate::model::fit_aspect(
                    (m.frame[2] - m.frame[0], m.frame[3] - m.frame[1]),
                    cell,
                );
                windows.push((m.handle, fit));
            }
        }
    }
    Scene {
        monitors: mapped,
        windows,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn members() -> Vec<Member> {
        vec![
            Member {
                app_rule: None,
                closed: false,
                handle: 1,
                token: 1,
                title: "One".into(),
                frame: [100, 100, 900, 700],
                focused: false,
                ready: true,
            },
            Member {
                app_rule: None,
                closed: false,
                handle: 2,
                token: 2,
                title: "Two".into(),
                frame: [200, 200, 1000, 800],
                focused: true,
                ready: true,
            },
        ]
    }
    #[test]
    fn actual_layout_preserves_positions_and_topmost_hit_testing() {
        let m = members();
        let s = arrange(&[[0, 0, 2000, 1200]], &m, [0, 0, 1000, 600], false);
        assert_eq!(s.windows[0].1, [50, 50, 450, 350]);
        assert_eq!(hit(&s.windows, 200, 200), Some(2));
        assert_eq!(m[0].frame, [100, 100, 900, 700]);
    }
    #[test]
    fn spread_reveals_overlapping_members_without_changing_saved_frames() {
        let m = members();
        let s = arrange(&[[0, 0, 2000, 1200]], &m, [0, 0, 1000, 600], true);
        assert_eq!(s.windows.len(), 2);
        assert_eq!(area(intersection(s.windows[0].1, s.windows[1].1)), 0);
        for (h, r) in &s.windows {
            assert_eq!(
                hit(&s.windows, (r[0] + r[2]) / 2, (r[1] + r[3]) / 2),
                Some(*h)
            );
        }
        assert_eq!(m[0].frame, [100, 100, 900, 700]);
    }
    #[test]
    fn spread_slots_remain_stable_when_hover_or_focus_changes_draw_order() {
        let monitors = [[0, 0, 2000, 1200]];
        let canvas = [0, 0, 1000, 600];
        let mut m = members();
        let before = arrange(&monitors, &m, canvas, true);
        m.reverse();
        m[0].focused = false;
        m[1].focused = true;
        let after = arrange(&monitors, &m, canvas, true);
        assert_eq!(before.windows, after.windows);
        // Actual desktop rendering still respects the incoming stacking order.
        let actual = arrange(&monitors, &m, canvas, false);
        assert_eq!(actual.windows[0].0, m[0].handle);
    }
    #[test]
    fn negative_origins_and_separate_monitors_share_one_scale() {
        let monitors = [[-1920, 0, 0, 1080], [0, -200, 2560, 1440]];
        let m = [
            Member {
                app_rule: None,
                closed: false,
                handle: 1,
                token: 1,
                title: "Left".into(),
                frame: [-1800, 20, -1000, 600],
                focused: false,
                ready: true,
            },
            Member {
                app_rule: None,
                closed: false,
                handle: 2,
                token: 2,
                title: "Right".into(),
                frame: [100, 0, 900, 700],
                focused: true,
                ready: true,
            },
        ];
        let s = arrange(&monitors, &m, [10, 20, 1010, 620], true);
        assert!(s.monitors[0][2] <= s.monitors[1][0]);
        for (h, r) in s.windows {
            let index = if h == 1 { 0 } else { 1 };
            assert!(contains(
                s.monitors[index],
                (r[0] + r[2]) / 2,
                (r[1] + r[3]) / 2
            ));
        }
    }
}

#[derive(Clone)]
pub struct Request {
    pub context: String,
    pub app_rule: Option<String>,
    pub action: usize,
    pub handle: u64,
    pub token: u64,
}
impl Request {
    pub fn matches(&self, handle: u64, token: u64) -> bool {
        self.handle == handle && self.token == token
    }
}
#[cfg(test)]
mod request_tests {
    use super::*;
    #[test]
    fn old_overview_requests_cannot_target_reenrolled_handles() {
        let r = Request {
            context: String::new(),
            app_rule: None,
            action: 2,
            handle: 100,
            token: 1,
        };
        assert!(r.matches(100, 1));
        assert!(!r.matches(100, 2));
        assert!(!r.matches(200, 1));
    }
}

#[cfg(test)]
mod sidebar_tests {
    use super::*;
    const TILE: Rect = [10, 48, 350, 198];
    const CANVAS: Rect = [18, 90, 342, 190];
    const VIEWPORT: Rect = [0, 48, 360, 600];
    #[test]
    fn overlapping_sidebar_previews_target_only_the_frontmost_window() {
        let windows = [(1, [20, 100, 200, 180]), (2, [120, 110, 280, 185])];
        assert_eq!(
            sidebar_hit(TILE, CANVAS, VIEWPORT, &windows, 150, 130),
            Some(SidebarTarget::Window(2))
        );
        assert_eq!(
            sidebar_hit(TILE, CANVAS, VIEWPORT, &windows, 50, 130),
            Some(SidebarTarget::Window(1))
        );
    }
    #[test]
    fn header_and_empty_canvas_open_the_app_even_if_source_bounds_extend_into_header() {
        let windows = [(1, [20, 60, 200, 180])];
        assert_eq!(
            sidebar_hit(TILE, CANVAS, VIEWPORT, &windows, 50, 70),
            Some(SidebarTarget::App)
        );
        assert_eq!(
            sidebar_hit(TILE, CANVAS, VIEWPORT, &windows, 310, 110),
            Some(SidebarTarget::App)
        );
        assert_eq!(
            sidebar_hit(TILE, CANVAS, VIEWPORT, &windows, 50, 130),
            Some(SidebarTarget::Window(1))
        );
    }
    #[test]
    fn scrolled_out_or_clipped_preview_pixels_cannot_target_a_window() {
        let windows = [(1, [0, 60, 360, 200])];
        assert_eq!(
            sidebar_hit(TILE, CANVAS, [0, 120, 360, 600], &windows, 50, 110),
            None
        );
        assert_eq!(
            sidebar_hit(TILE, CANVAS, VIEWPORT, &windows, 15, 130),
            Some(SidebarTarget::App)
        );
        assert_eq!(
            sidebar_hit(TILE, CANVAS, VIEWPORT, &windows, 355, 130),
            None
        );
    }
}

/// Physical-pixel flyout placement. Prefer beside the tile; shrink to the available side.
pub fn flyout_bounds(anchor: Rect, work: Rect, preferred: (i32, i32), gap: i32) -> Rect {
    let width = (work[2] - work[0]).max(1);
    let height = (work[3] - work[1]).max(1);
    let gap = gap.max(0);
    let right_start = (anchor[2] + gap).max(work[0]).min(work[2]);
    let left_end = (anchor[0] - gap).max(work[0]).min(work[2]);
    let right = (work[2] - right_start).max(0);
    let left = (left_end - work[0]).max(0);
    let wanted = preferred.0.max(1).min(width);
    let (x, w) = if right >= wanted || (right >= left && right > 0) {
        (right_start, wanted.min(right))
    } else if left > 0 {
        let w = wanted.min(left);
        (left_end - w, w)
    } else {
        (work[0], wanted)
    };
    let h = preferred.1.max(1).min(height);
    let y = anchor[1].clamp(work[1], work[3] - h);
    [x, y, x + w, y + h]
}
#[cfg(test)]
mod flyout_tests {
    use super::*;
    #[test]
    fn opens_beside_the_tile_and_clamps_near_the_bottom() {
        let r = flyout_bounds([0, 700, 360, 850], [360, 0, 1920, 1040], (900, 640), 8);
        assert_eq!(r, [368, 400, 1268, 1040]);
    }
    #[test]
    fn chooses_left_when_right_is_full_and_handles_negative_monitor_origins() {
        let r = flyout_bounds([-350, 0, 0, 150], [-1920, -200, 0, 880], (900, 640), 8);
        assert_eq!(r, [-1258, 0, -358, 640]);
    }
    #[test]
    fn shrinks_to_scaled_work_area_instead_of_running_off_screen() {
        let r = flyout_bounds([0, 1100, 810, 1450], [810, 0, 2560, 1512], (2025, 1440), 18);
        assert_eq!(r, [828, 72, 2560, 1512]);
        assert_eq!(
            flyout_bounds([-260, 60, -100, 160], [-100, 40, 300, 340], (900, 640), 8),
            [-92, 40, 300, 340]
        );
    }
    #[test]
    fn right_dock_flyout_opens_inward_with_normal_and_auto_hide_reservations() {
        for work_right in [1660, 1919] {
            let r = flyout_bounds(
                [1660, 700, 1920, 860],
                [0, 0, work_right, 1040],
                (900, 640),
                8,
            );
            assert_eq!(r, [752, 400, 1652, 1040]);
        }
    }
    #[test]
    fn remains_inside_work_area_when_no_side_has_room() {
        assert_eq!(
            flyout_bounds([0, 0, 300, 400], [0, 0, 300, 400], (900, 640), 8),
            [0, 0, 300, 400]
        );
    }
}

/// Remembers the flyout at the start of a sidebar context gesture. Outside-click
/// dismissal runs before WM_CONTEXTMENU, so current visibility alone is too late.
#[derive(Default)]
pub struct OverviewContext(Option<String>);
impl OverviewContext {
    pub fn begin(&mut self, visible: Option<String>) {
        self.0 = visible;
    }
    pub fn capture(&mut self, visible: Option<String>) {
        if visible.is_some() {
            self.begin(visible);
        }
    }
    pub fn clear(&mut self) {
        self.0 = None;
    }
    pub fn closes(&mut self, requested: &str, visible: Option<&str>) -> bool {
        self.0.take().as_deref().or(visible) == Some(requested)
    }
}
#[cfg(test)]
mod context_tests {
    use super::OverviewContext;
    #[test]
    fn same_group_closes_even_after_outside_dismissal() {
        for key in ["app:explorer", "custom:7"] {
            let mut context = OverviewContext::default();
            context.begin(Some(key.into()));
            context.capture(None); // Deactivation may precede queued button-down.
            assert!(context.closes(key, None));
            assert!(!context.closes(key, None));
        }
    }
    #[test]
    fn another_group_opens_and_completed_gestures_do_not_toggle_later() {
        let mut context = OverviewContext::default();
        context.begin(Some("app:a".into()));
        assert!(!context.closes("custom:b", None));
        context.begin(Some("app:a".into()));
        context.clear();
        assert!(!context.closes("app:a", None));
        assert!(context.closes("custom:b", Some("custom:b")));
        context.begin(Some("app:a".into()));
        context.begin(None);
        assert!(!context.closes("app:a", None));
    }
}
