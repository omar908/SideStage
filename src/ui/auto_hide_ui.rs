//! Sidebar visibility only; source windows and stage actions remain independent.
use super::*;
impl App {
    pub(super) unsafe fn publish_panel_options(&self) {
        use crate::panel_geometry::*;
        if self.panel.side == Side::Right {
            SetPropW(self.window, SIDE_PROPERTY, 1usize as HANDLE);
        } else {
            RemovePropW(self.window, SIDE_PROPERTY);
        }
    }
    pub(super) unsafe fn set_panel_options(&mut self, options: crate::panel_geometry::Options) {
        self.cancel_peek();
        if let Some(w) = &self.overview {
            w.hide();
        }
        self.panel = options;
        self.publish_panel_options();
        self.auto_hide.hold_open();
        if self.auto_hide.enabled {
            self.apply_panel_visibility();
        } else {
            if self.dock.is_none() {
                self.move_to_monitor();
            }
            if let Err(e) = self.place_dock() {
                self.notice = e;
            }
            self.layout();
        }
        self.save_preferences();
    }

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
            self.cancel_peek();
            SetPropW(
                self.window,
                windows_sys::core::w!("StageManager.AutoHidden"),
                1usize as HANDLE,
            );
            SetWindowLongPtrW(
                self.window,
                GWL_STYLE,
                (style & !(WS_VSCROLL | WS_THICKFRAME)) as isize,
            );
            if let Some(w) = &self.overview {
                w.hide();
            }
            self.sidebar_hover = None;
        } else {
            RemovePropW(
                self.window,
                windows_sys::core::w!("StageManager.AutoHidden"),
            );
            SetWindowLongPtrW(
                self.window,
                GWL_STYLE,
                (style & !(WS_THICKFRAME | WS_VSCROLL)) as isize,
            );
        }
        let mut r = RECT::default();
        GetWindowRect(self.window, &mut r);
        let width = if self.auto_hide.hidden {
            1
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
        // Layout may remove an unnecessary native scroll bar. Recalculate the
        // client area after that decision so a reveal cannot retain its gutter.
        SetWindowPos(
            self.window,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        self.layout();
        // Rebuild child surfaces too: they were clipped to a single physical
        // pixel while hidden, even if their logical bounds did not change.
        RedrawWindow(
            self.window,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME,
        );
    }
    pub(super) unsafe fn reveal_panel(&mut self) {
        if self.fullscreen_pause.paused {
            return;
        }
        self.auto_hide.hold_open();
        if self.auto_hide.hidden {
            self.auto_hide.hidden = false;
            self.apply_panel_visibility();
        }
    }
    pub(super) unsafe fn auto_hide_tick(&mut self) {
        if self.fullscreen_pause.paused || !self.auto_hide.enabled {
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
        let bounds = if self.auto_hide.hidden {
            self.dock
                .as_ref()
                .and_then(|dock| dock.hover_bounds())
                .unwrap_or([r.left, r.top, r.right, r.bottom])
        } else {
            [r.left, r.top, r.right, r.bottom]
        };
        let inside = crate::spatial_model::contains(bounds, p.x, p.y);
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

/// Run modal prompts without holding the App borrow; the owner can keep pumping.
pub(super) unsafe fn custom_target(ptr: *const RefCell<App>, owner: HWND) {
    let initial = {
        let Ok(mut app) = (*ptr).try_borrow_mut() else {
            return;
        };
        app.reveal_panel();
        app.panel.target.logical().to_string()
    };
    SetPropW(
        owner,
        windows_sys::core::w!("StageManager.MenuOpen"),
        1usize as HANDLE,
    );
    let result = crate::dialogs::text_prompt(
        owner,
        "Auto-hide hover target",
        &initial,
        None,
        "Width in logical pixels",
        Some("Enter 0.5 to 32 (for example 1.5). Windows scaling applies."),
        Some(|v| crate::panel_geometry::Target::parse(v).map(|_| ())),
    );
    RemovePropW(owner, windows_sys::core::w!("StageManager.MenuOpen"));
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        app.auto_hide.hold_open();
        match result {
            Ok(Some(answer)) => match crate::panel_geometry::Target::parse(&answer.name) {
                Ok(target) => {
                    app.run_setting(crate::settings_model::Change::Target(target));
                }
                Err(e) => app.show_error(e),
            },
            Ok(None) => {}
            Err(e) => app.show_error(e),
        }
    }
}
