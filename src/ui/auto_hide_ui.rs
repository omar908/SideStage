//! Sidebar visibility only; source windows and stage actions remain independent.
use super::*;
impl App {
    pub(super) unsafe fn set_auto_hide(&mut self, enabled: bool) {
        if enabled == self.auto_hide.enabled {
            return;
        }
        if enabled && self.dock.is_none() {
            self.notice = "Resume enrollment before enabling auto-hide.".into();
            return;
        }
        if enabled {
            let mut r = RECT::default();
            GetWindowRect(self.window, &mut r);
            self.expanded_width = (((r.right - r.left) as f64 / self.scale).round() as i32)
                .max(crate::sidebar_layout::RAIL_WIDTH);
        }
        self.auto_hide.set_enabled(enabled);
        if enabled {
            SetTimer(self.window, 4, 100, None);
        } else {
            KillTimer(self.window, 4);
        }
        self.apply_panel_visibility();
    }
    pub(super) unsafe fn apply_panel_visibility(&mut self) {
        let style = GetWindowLongPtrW(self.window, GWL_STYLE) as u32;
        if self.auto_hide.hidden {
            SetPropW(
                self.window,
                windows_sys::core::w!("StageManager.AutoHidden"),
                1usize as HANDLE,
            );
            SetWindowLongPtrW(self.window, GWL_STYLE, (style & !WS_VSCROLL) as isize);
            if let Some(w) = &self.overview {
                w.hide();
            }
            self.sidebar_hover = None;
        } else {
            RemovePropW(
                self.window,
                windows_sys::core::w!("StageManager.AutoHidden"),
            );
            SetWindowLongPtrW(self.window, GWL_STYLE, (style | WS_VSCROLL) as isize);
        }
        let mut r = RECT::default();
        GetWindowRect(self.window, &mut r);
        let width = if self.auto_hide.hidden {
            crate::auto_hide::edge_pixels(self.scale)
        } else {
            self.px(self.expanded_width)
        };
        SetWindowPos(
            self.window,
            null_mut(),
            0,
            0,
            width,
            r.bottom - r.top,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        if let Err(e) = self.place_dock() {
            self.notice = e;
        }
        self.layout();
    }
    pub(super) unsafe fn reveal_panel(&mut self) {
        self.auto_hide.hold_open();
        if self.auto_hide.hidden {
            self.auto_hide.hidden = false;
            self.apply_panel_visibility();
        }
    }
    pub(super) unsafe fn auto_hide_tick(&mut self) {
        if !self.auto_hide.enabled {
            return;
        }
        if self.dock.is_none() {
            self.set_auto_hide(false);
            return;
        }
        let mut r = RECT::default();
        let mut p = POINT::default();
        if GetWindowRect(self.window, &mut r) == 0 || GetCursorPos(&mut p) == 0 {
            return;
        }
        let inside = p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
        let capture = GetCapture();
        let held = self.resizing_sidebar
            || !GetPropW(self.window, windows_sys::core::w!("StageManager.MenuOpen")).is_null()
            || self.overview.as_ref().is_some_and(|w| w.visible())
            || capture == self.window
            || (!capture.is_null() && IsChild(self.window, capture) != 0);
        if self
            .auto_hide
            .update(
                windows_sys::Win32::System::SystemInformation::GetTickCount64(),
                inside,
                held,
            )
            .is_some()
        {
            self.apply_panel_visibility();
        }
    }
}
