//! Spread browsing: scrollable stable cards and passive selected-window detail.
use super::*;
use windows_sys::Win32::UI::{
    Controls::SetScrollInfo,
    Input::KeyboardAndMouse::{
        VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_UP,
    },
};
impl State {
    pub(super) unsafe fn hit_at(&self, h: HWND, x: i32, y: i32) -> Option<u64> {
        if !spatial_model::contains(self.canvas(h), x, y) {
            return None;
        }
        if self.spread {
            self.spread_layout
                .as_ref()
                .and_then(|grid| grid.hit(x, y))
                .or_else(|| self.detail.hit(x, y))
        } else {
            spatial_model::hit(&self.scene.windows, x, y)
        }
    }
    pub(super) unsafe fn layout_spread(&mut self, h: HWND, members: &[Member], canvas: Rect) {
        let grid = crate::spread_model::arrange(
            members,
            canvas,
            self.dpi.max(96) as f64 / 96.,
            self.spread_offset,
        );
        self.spread_offset = grid.offset;
        let bar = GetDlgItem(h, GRID_SCROLL as i32);
        let a = grid.scrollbar;
        MoveWindow(
            bar,
            a[0],
            a[1],
            (a[2] - a[0]).max(1),
            (a[3] - a[1]).max(1),
            1,
        );
        let info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: (grid.content_height - 1).max(0),
            nPage: (grid.viewport[3] - grid.viewport[1]).max(0) as u32,
            nPos: grid.offset,
            ..Default::default()
        };
        SetScrollInfo(bar, SB_CTL, &info, 1);
        ShowWindow(
            bar,
            if self.visible && grid.max_scroll > 0 {
                SW_SHOWNA
            } else {
                SW_HIDE
            },
        );
        for e in &self.entries {
            if let Some(renderer) = &e.renderer {
                let area = grid
                    .cards
                    .iter()
                    .find(|c| c.handle == e.data.handle)
                    .map(|c| c.image)
                    .unwrap_or([0; 4]);
                renderer.layout(area, if self.visible { grid.viewport } else { [0; 4] });
            }
        }
        let selected = self
            .entries
            .iter()
            .find(|e| Some(e.data.handle) == self.selected)
            .map(|e| &e.data);
        self.detail.update(
            h,
            self.backend,
            selected,
            grid.detail,
            self.dpi.max(96) as f64 / 96.,
            self.visible,
        );
        self.scene = Scene {
            monitors: Vec::new(),
            windows: grid.cards.iter().map(|c| (c.handle, c.area)).collect(),
        };
        self.spread_layout = Some(grid);
    }
    pub(super) unsafe fn paint_spread(&self, paint: &crate::appearance::Paint<'_>) -> Vec<RECT> {
        let mut opaque = Vec::new();
        let Some(grid) = &self.spread_layout else {
            return opaque;
        };
        if let Some(r) = self.detail.paint(paint, &self.visuals) {
            opaque.push(r);
        }
        let dc = paint.dc;
        let saved = SaveDC(dc);
        let v = grid.viewport;
        IntersectClipRect(dc, v[0], v[1], v[2], v[3]);
        let rect = |a: Rect| RECT {
            left: a[0],
            top: a[1],
            right: a[2],
            bottom: a[3],
        };
        for card in &grid.cards {
            let clipped = spatial_model::intersection(card.area, v);
            if clipped[2] <= clipped[0] || clipped[3] <= clipped[1] {
                continue;
            }
            let Some(entry) = self.entries.iter().find(|e| e.data.handle == card.handle) else {
                continue;
            };
            paint.frame(
                rect(card.area),
                if entry.data.available() && Some(card.handle) == self.selected {
                    self.visuals.accent()
                } else {
                    self.visuals.border()
                },
            );
            paint.opaque(rect(card.image), self.visuals.panel());
            let image = spatial_model::intersection(card.image, v);
            if image[2] > image[0] && image[3] > image[1] {
                opaque.push(rect(image));
            }
            if !entry.data.available() {
                paint.placeholder(rect(card.image), &entry.data.title);
            } else if let Some(renderer) = &entry.renderer {
                renderer.paint(dc, card.image);
            } else {
                paint.text(
                    "Preparing preview…",
                    rect(card.image),
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    self.visuals.text(),
                );
            }
            if let Some(title) = grid.title_region(card, self.px(2), self.px(18)) {
                paint.text(
                    &entry.data.title,
                    rect(title),
                    DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX | DT_EDITCONTROL,
                    if entry.data.available() {
                        self.visuals.text()
                    } else {
                        self.visuals.muted()
                    },
                );
            }
        }
        RestoreDC(dc, saved);
        if grid.more_above() {
            paint.text(
                "↑ More above",
                rect(grid.above),
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                self.visuals.text(),
            );
        }
        if grid.more_below() {
            paint.text(
                "↓ More below",
                rect(grid.below),
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                self.visuals.text(),
            );
        }

        opaque
    }
    pub(super) unsafe fn scroll_spread(&mut self, h: HWND, target: i32) {
        self.clear_title_hint();
        let max = self
            .spread_layout
            .as_ref()
            .map(|g| g.max_scroll)
            .unwrap_or(0);
        let target = target.clamp(0, max);
        if target != self.spread_offset {
            self.spread_offset = target;
            self.hover = None;
            self.layout(h);
        }
    }
    pub(super) unsafe fn scroll_command(&mut self, h: HWND, command: i32) {
        let Some(grid) = &self.spread_layout else {
            return;
        };
        let page = (grid.viewport[3] - grid.viewport[1]).max(1);
        let mut info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_TRACKPOS,
            ..Default::default()
        };
        GetScrollInfo(GetDlgItem(h, GRID_SCROLL as i32), SB_CTL, &mut info);
        let target = match command {
            SB_LINEUP => self.spread_offset - self.px(40),
            SB_LINEDOWN => self.spread_offset + self.px(40),
            SB_PAGEUP => self.spread_offset - page,
            SB_PAGEDOWN => self.spread_offset + page,
            SB_THUMBPOSITION | SB_THUMBTRACK => info.nTrackPos,
            SB_TOP => 0,
            SB_BOTTOM => grid.max_scroll,
            _ => return,
        };
        self.scroll_spread(h, target);
    }
    pub(super) unsafe fn navigate_spread(&mut self, h: HWND, key: u16) -> bool {
        let Some(grid) = &self.spread_layout else {
            return false;
        };
        let page = ((grid.viewport[3] - grid.viewport[1]) / grid.step).max(1) * grid.columns as i32;
        let delta = match key {
            VK_LEFT => -1,
            VK_RIGHT => 1,
            VK_UP => -(grid.columns as i32),
            VK_DOWN => grid.columns as i32,
            VK_PRIOR => -page,
            VK_NEXT => page,
            VK_HOME => -(grid.cards.len() as i32),
            VK_END => grid.cards.len() as i32,
            _ => return false,
        };
        self.selected = grid.navigate(self.selected, delta);
        self.hover = None;
        if let Some(id) = self.selected {
            self.spread_offset = grid.reveal(id);
        }
        self.layout(h);
        true
    }
}
