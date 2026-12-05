//! DPI-aware responsive layout and content scrolling.
use super::*;
// Never reuse old child-window pixels when moving rows; all surfaces repaint after layout.
unsafe fn position(h: HWND, x: i32, y: i32, width: i32, height: i32, _redraw: i32) {
    SetWindowPos(
        h,
        null_mut(),
        x,
        y,
        width,
        height,
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_NOREDRAW,
    );
}
unsafe fn set_visibility(h: HWND, show: i32) {
    let current = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0;
    if current != (show != SW_HIDE) {
        ShowWindow(h, show);
    }
}
impl State {
    pub(super) unsafe fn dropdown_open(&self, h: HWND) -> bool {
        SendMessageW(
            GetDlgItem(h, NARROW_CATEGORY as i32),
            CB_GETDROPPEDSTATE,
            0,
            0,
        ) != 0
            || KEYS
                .into_iter()
                .filter(|k| !k.choices().is_empty() || *k == Key::Monitor)
                .any(|k| {
                    SendMessageW(
                        GetDlgItem(self.pane, (INPUT + k as usize) as i32),
                        CB_GETDROPPEDSTATE,
                        0,
                        0,
                    ) != 0
                })
    }

    pub(super) unsafe fn ensure_row(&mut self, h: HWND, key: Key) {
        let visible: Vec<Key> = KEYS
            .into_iter()
            .filter(|k| k.category() == self.category)
            .collect();
        if let Some(index) = visible.iter().position(|k| *k == key) {
            self.ensure_span(h, index as i32 * 140, 132);
        }
    }

    pub(super) unsafe fn ensure_span(&mut self, h: HWND, top: i32, height: i32) {
        if self.dropdown_open(h) {
            return;
        }
        let old_offset = self.offset;
        let y = self.px(top);
        let height = self.px(height);
        let mut client = RECT::default();
        GetClientRect(self.pane, &mut client);
        if y < self.offset {
            self.offset = y;
        } else if y + height > self.offset + client.bottom {
            self.offset = y + height - client.bottom;
        }
        if self.offset != old_offset {
            self.layout(h);
        }
    }
    pub(super) unsafe fn ensure_advanced(&mut self, h: HWND, index: usize) {
        if self.category == 4 && index < 4 {
            let count = KEYS.iter().filter(|k| k.category() == 4).count() as i32;
            self.ensure_span(h, count * 140 + index as i32 * 40, 32);
        }
    }
    pub(super) unsafe fn layout(&mut self, h: HWND) {
        if self.pane.is_null() || self.dropdown_open(h) {
            return;
        }
        let dpi = GetDpiForWindow(h).max(96);
        if self.dpi != dpi || self.font.is_null() {
            let old = self.font;
            self.dpi = dpi;
            self.font = CreateFontW(
                -self.px(14),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide("Segoe UI").as_ptr(),
            );
            for id in [CATEGORY, NARROW_CATEGORY, INTRO, FOOTER, SAVE_RETRY] {
                SendMessageW(GetDlgItem(h, id as i32), WM_SETFONT, self.font as usize, 1);
            }
            for key in KEYS {
                for base in [INPUT, LABEL, DEFAULT, RESET, STATUS, RETRY] {
                    SendMessageW(
                        GetDlgItem(self.pane, (base + key as usize) as i32),
                        WM_SETFONT,
                        self.font as usize,
                        1,
                    );
                }
            }
            for id in [DIAGNOSTICS, REPAIR, UPDATES, EXCLUDED] {
                SendMessageW(
                    GetDlgItem(self.pane, id as i32),
                    WM_SETFONT,
                    self.font as usize,
                    1,
                );
            }
            if !old.is_null() {
                DeleteObject(old);
            }
        }
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let wide_mode = self.wide(h);
        let left = if wide_mode { self.px(164) } else { self.px(12) };
        let top = if wide_mode { self.px(52) } else { self.px(92) };
        let bottom = self.px(56);
        let width = (r.right - left - self.px(12)).max(1);
        let height = (r.bottom - top - bottom).max(1);
        set_visibility(
            GetDlgItem(h, CATEGORY as i32),
            if wide_mode { SW_SHOWNA } else { SW_HIDE },
        );
        set_visibility(
            GetDlgItem(h, NARROW_CATEGORY as i32),
            if wide_mode { SW_HIDE } else { SW_SHOWNA },
        );
        position(
            GetDlgItem(h, CATEGORY as i32),
            self.px(12),
            self.px(52),
            self.px(140),
            (r.bottom - self.px(112)).max(1),
            1,
        );
        position(
            GetDlgItem(h, NARROW_CATEGORY as i32),
            self.px(12),
            self.px(48),
            (r.right - self.px(24)).max(1),
            self.px(200),
            1,
        );
        position(
            GetDlgItem(h, INTRO as i32),
            self.px(12),
            self.px(10),
            (r.right - self.px(24)).max(1),
            self.px(36),
            1,
        );
        position(self.pane, left, top, width, height, 1);
        position(
            GetDlgItem(h, FOOTER as i32),
            self.px(12),
            r.bottom - self.px(48),
            (r.right - self.px(if self.save_error.is_some() { 154 } else { 24 })).max(1),
            self.px(42),
            1,
        );
        position(
            GetDlgItem(h, SAVE_RETRY as i32),
            r.right - self.px(136),
            r.bottom - self.px(44),
            self.px(124),
            self.px(30),
            1,
        );
        set_visibility(
            GetDlgItem(h, SAVE_RETRY as i32),
            if self.save_error.is_some() {
                SW_SHOWNA
            } else {
                SW_HIDE
            },
        );
        let count = KEYS
            .iter()
            .filter(|k| k.category() == self.category)
            .count() as i32;
        let content = self.px(count * 140 + if self.category == 4 { 172 } else { 0 });
        self.offset = self.offset.clamp(0, (content - height).max(0));
        let info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
            nMin: 0,
            nMax: (content - 1).max(0),
            nPage: height as u32,
            nPos: self.offset,
            ..Default::default()
        };
        SetScrollInfo(self.pane, SB_VERT, &info, 0);
        let mut pane = RECT::default();
        GetClientRect(self.pane, &mut pane);
        let row_width = (pane.right - self.px(24)).max(self.px(160));
        let mut index = 0;
        for key in KEYS {
            let visible = key.category() == self.category;
            let y = self.px(index * 140) - self.offset;
            for base in [LABEL, DEFAULT, INPUT, RESET, STATUS, RETRY] {
                let child = GetDlgItem(self.pane, (base + key as usize) as i32);
                let wants = visible
                    && (base != RETRY
                        || matches!(
                            self.feedback.get(&key),
                            Some(Feedback::Error(_) | Feedback::SaveError(_))
                        ));
                set_visibility(child, if wants { SW_SHOWNA } else { SW_HIDE });
            }
            if visible {
                let x = self.px(12);
                let field = (row_width - self.px(156)).max(self.px(80));
                for (base, dx, dy, w, hei) in [
                    (LABEL, 0, 0, row_width, 24),
                    (DEFAULT, 0, 25, row_width, 22),
                    (
                        INPUT,
                        0,
                        50,
                        field,
                        if key.numeric() || key.toggle() || key == Key::Background {
                            30
                        } else {
                            190
                        },
                    ),
                    (RESET, row_width - self.px(146), 50, self.px(70), 30),
                    (RETRY, row_width - self.px(70), 50, self.px(70), 30),
                    (STATUS, 0, 86, row_width, 46),
                ] {
                    position(
                        GetDlgItem(self.pane, (base + key as usize) as i32),
                        x + dx,
                        y + self.px(dy),
                        w,
                        self.px(hei),
                        1,
                    );
                }
                index += 1;
            }
        }
        for (n, id) in [DIAGNOSTICS, REPAIR, UPDATES, EXCLUDED]
            .into_iter()
            .enumerate()
        {
            set_visibility(
                GetDlgItem(self.pane, id as i32),
                if self.category == 4 {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
            position(
                GetDlgItem(self.pane, id as i32),
                self.px(12),
                self.px(count * 140 + n as i32 * 40) - self.offset,
                row_width,
                self.px(32),
                1,
            );
        }
        RedrawWindow(
            h,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME,
        );
        RedrawWindow(
            self.pane,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME,
        );
    }
    pub(super) unsafe fn scroll(&mut self, h: HWND, amount: i32) {
        self.offset = self.offset.saturating_add(amount);
        self.layout(h);
    }
}
