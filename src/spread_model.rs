//! Scrollable app-window browsing geometry, independent of native windows.
use crate::spatial_model::{self, Member, Rect};
pub struct Card {
    pub handle: u64,
    pub area: Rect,
    pub image: Rect,
    pub title: Rect,
}
pub struct Layout {
    pub detail: Rect,
    pub viewport: Rect,
    pub above: Rect,
    pub below: Rect,
    pub scrollbar: Rect,
    pub cards: Vec<Card>,
    pub columns: usize,
    pub step: i32,
    pub offset: i32,
    pub max_scroll: i32,
    pub content_height: i32,
}
pub fn arrange(members: &[Member], canvas: Rect, scale: f64, offset: i32) -> Layout {
    let px = |v: f64| (v * scale).round().max(1.) as i32;
    let gap = px(12.);
    let mut detail = canvas;
    let mut grid = canvas;
    if canvas[2] - canvas[0] >= px(620.) {
        let split = canvas[0] + (canvas[2] - canvas[0]) * 55 / 100;
        detail[2] = split - gap / 2;
        grid[0] = split + gap / 2;
    } else {
        let split = canvas[1] + (canvas[3] - canvas[1]) * 48 / 100;
        detail[3] = (split - gap / 2).max(canvas[1]);
        grid[1] = (split + gap / 2).min(canvas[3]);
    }
    let scrollbar = [(grid[2] - px(16.)).max(grid[0]), grid[1], grid[2], grid[3]];
    let hint_height = px(24.).min(((grid[3] - grid[1]).max(0) / 4).max(0));
    let above = [
        grid[0],
        grid[1],
        (scrollbar[0] - px(4.)).max(grid[0]),
        grid[1] + hint_height,
    ];
    let below = [grid[0], grid[3] - hint_height, above[2], grid[3]];
    let viewport = [
        grid[0],
        above[3],
        (scrollbar[0] - px(4.)).max(grid[0]),
        below[1],
    ];
    let width = (viewport[2] - viewport[0]).max(1);
    let height = (viewport[3] - viewport[1]).max(0);
    let columns = ((width + gap) / (px(160.) + gap)).clamp(1, 3) as usize;
    let card_width = ((width - gap * (columns as i32 - 1)) / columns as i32).max(1);
    let image_height = (card_width * 10 / 16).max(1);
    let body = image_height + px(44.);
    let step = body + gap;
    let rows = members.len().div_ceil(columns);
    let content_height = (rows as i32 * step - gap).max(0);
    let max_scroll = (content_height - height).max(0);
    let offset = offset.clamp(0, max_scroll);
    let mut sorted = members.iter().collect::<Vec<_>>();
    sorted.sort_by_key(|m| m.token);
    let cards = sorted
        .into_iter()
        .enumerate()
        .map(|(i, m)| {
            let left = viewport[0] + (i % columns) as i32 * (card_width + gap);
            let top = viewport[1] + (i / columns) as i32 * step - offset;
            Card {
                handle: m.handle,
                area: [left, top, left + card_width, top + body],
                image: [
                    left + 3,
                    top + 3,
                    left + card_width - 3,
                    top + image_height - 3,
                ],
                title: [
                    left + px(5.),
                    top + image_height + px(3.),
                    left + card_width - px(5.),
                    top + body - px(3.),
                ],
            }
        })
        .collect();
    Layout {
        detail,
        viewport,
        above,
        below,
        scrollbar,
        cards,
        columns,
        step,
        offset,
        max_scroll,
        content_height,
    }
}
impl Layout {
    pub fn title_region(&self, card: &Card, padding: i32, min_height: i32) -> Option<Rect> {
        let mut r = spatial_model::intersection(card.title, self.viewport);
        r[1] += padding;
        r[3] -= padding;
        (r[2] > r[0] && r[3] - r[1] >= min_height).then_some(r)
    }
    pub fn more_above(&self) -> bool {
        self.offset > 0
    }
    pub fn more_below(&self) -> bool {
        self.offset < self.max_scroll
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<u64> {
        if !spatial_model::contains(self.viewport, x, y) {
            return None;
        }
        self.cards
            .iter()
            .find(|c| spatial_model::contains(c.area, x, y))
            .map(|c| c.handle)
    }
    pub fn reveal(&self, id: u64) -> i32 {
        self.cards
            .iter()
            .find(|c| c.handle == id)
            .map(|c| {
                if c.area[1] < self.viewport[1] {
                    self.offset + c.area[1] - self.viewport[1]
                } else if c.area[3] > self.viewport[3] {
                    self.offset + c.area[3] - self.viewport[3]
                } else {
                    self.offset
                }
            })
            .unwrap_or(self.offset)
            .clamp(0, self.max_scroll)
    }
    pub fn navigate(&self, selected: Option<u64>, delta: i32) -> Option<u64> {
        if self.cards.is_empty() {
            return None;
        }
        let current = self
            .cards
            .iter()
            .position(|c| Some(c.handle) == selected)
            .unwrap_or(0) as i32;
        Some(self.cards[(current + delta).clamp(0, self.cards.len() as i32 - 1) as usize].handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn members(count: usize) -> Vec<Member> {
        (0..count)
            .map(|i| Member {
                app_rule: None,
                closed: false,
                handle: i as u64 + 1,
                token: i as u64 + 100,
                title: format!("Explorer folder {i}"),
                frame: [0, 0, 1200, 800],
                focused: false,
                ready: true,
            })
            .collect()
    }
    #[test]
    fn partially_scrolled_titles_stay_inside_viewport_with_halo_room() {
        for offset in [0, 1, 20, 100, 175, 240] {
            let grid = arrange(&members(40), [0, 0, 880, 500], 1., offset);
            for card in &grid.cards {
                if let Some(r) = grid.title_region(card, 2, 18) {
                    assert!(r[1] >= grid.viewport[1] + 2 && r[3] <= grid.viewport[3] - 2);
                    assert!(r[1] >= grid.above[3] && r[3] <= grid.below[1]);
                }
            }
        }
    }
    #[test]
    fn overflow_cues_follow_scroll_limits_without_shifting_the_grid() {
        let m = members(100);
        let top = arrange(&m, [0, 0, 880, 500], 1., 0);
        let middle = arrange(&m, [0, 0, 880, 500], 1., top.max_scroll / 2);
        let bottom = arrange(&m, [0, 0, 880, 500], 1., top.max_scroll);
        assert!(!top.more_above() && top.more_below());
        assert!(middle.more_above() && middle.more_below());
        assert!(bottom.more_above() && !bottom.more_below());
        assert_eq!(top.viewport, middle.viewport);
        assert_eq!(top.viewport, bottom.viewport);
        assert_eq!(top.hit(top.above[0] + 5, top.above[1] + 5), None);
        assert_eq!(bottom.hit(bottom.below[0] + 5, bottom.below[1] + 5), None);
        let short = arrange(&members(1), [0, 0, 880, 500], 1., 0);
        assert!(!short.more_above() && !short.more_below());
    }
    #[test]
    fn more_windows_scroll_instead_of_shrinking_cards() {
        let few = arrange(&members(8), [10, 52, 890, 550], 1., 0);
        let many = arrange(&members(100), [10, 52, 890, 550], 1., 0);
        assert_eq!(few.cards[0].area, many.cards[0].area);
        assert_eq!(few.step, many.step);
        assert_eq!(few.detail, many.detail);
        assert!(many.max_scroll > few.max_scroll);
    }
    #[test]
    fn focus_hover_title_updates_cannot_reorder_grid_or_reset_scroll() {
        let mut m = members(32);
        let before = arrange(&m, [0, 0, 880, 500], 1., 200);
        m.reverse();
        m[0].focused = true;
        m[1].title = "Renamed folder".into();
        let after = arrange(&m, [0, 0, 880, 500], 1., 200);
        assert_eq!(before.offset, after.offset);
        assert_eq!(
            before
                .cards
                .iter()
                .map(|c| (c.handle, c.area))
                .collect::<Vec<_>>(),
            after
                .cards
                .iter()
                .map(|c| (c.handle, c.area))
                .collect::<Vec<_>>()
        );
    }
    #[test]
    fn scrolled_hits_stay_inside_grid_and_never_target_detail_or_scrollbar() {
        let grid = arrange(&members(40), [0, 0, 880, 500], 1., 200);
        assert_eq!(grid.hit(grid.detail[0] + 10, grid.detail[1] + 10), None);
        assert_eq!(grid.hit(grid.scrollbar[0], 20), None);
        assert_eq!(grid.hit(grid.viewport[0], grid.viewport[3]), None);
        for c in &grid.cards {
            let r = spatial_model::intersection(c.area, grid.viewport);
            if r[2] > r[0] && r[3] > r[1] {
                assert_eq!(grid.hit(r[0], r[1]), Some(c.handle));
            }
        }
    }
    #[test]
    fn keyboard_selection_reveals_last_card_and_scroll_clamps_after_closing_windows() {
        let m = members(40);
        let grid = arrange(&m, [0, 0, 880, 500], 1., 0);
        let id = grid.navigate(Some(1), 100).unwrap();
        assert_eq!(id, 40);
        let offset = grid.reveal(id);
        assert!(offset > 0);
        let end = arrange(&m, [0, 0, 880, 500], 1., offset);
        let c = end.cards.last().unwrap();
        assert!(c.area[1] >= end.viewport[1] && c.area[3] <= end.viewport[3]);
        assert_eq!(arrange(&members(1), [0, 0, 880, 500], 1., offset).offset, 0);
        assert!(arrange(&[], [0, 0, 880, 500], 1., 0)
            .navigate(None, 1)
            .is_none());
    }
    #[test]
    fn detail_and_grid_fit_both_side_by_side_and_stacked_at_mixed_scaling() {
        for scale in [1., 1.5, 2.25] {
            for width in [320., 600., 880.] {
                let canvas = [0, 0, (width * scale) as i32, (500. * scale) as i32];
                let grid = arrange(&members(30), canvas, scale, 0);
                for r in [grid.detail, grid.viewport, grid.scrollbar] {
                    assert!(
                        r[0] >= canvas[0]
                            && r[1] >= canvas[1]
                            && r[2] <= canvas[2]
                            && r[3] <= canvas[3]
                    );
                    assert!(r[2] > r[0] && r[3] > r[1]);
                }
                let overlap = spatial_model::intersection(grid.detail, grid.viewport);
                assert!(overlap[2] <= overlap[0] || overlap[3] <= overlap[1]);
                assert!(grid.cards[0].area[2] - grid.cards[0].area[0] >= (150. * scale) as i32);
            }
        }
    }
}
