//! Fullscreen pause changes only panel/dock visibility and automatic actions.
//! Entry never moves a source; exit restores normal docking without activating a group.
use super::*;
impl App {
    unsafe fn foreground_is_fullscreen(&self) -> bool {
        let h = GetForegroundWindow();
        if h.is_null()
            || platform::pid(h) == GetCurrentProcessId()
            || IsWindowVisible(h) == 0
            || IsIconic(h) != 0
            || platform::exclusion_reason(h).is_some()
        {
            return false;
        }
        let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        if monitor != MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST) {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut bounds = RECT::default();
        if GetMonitorInfoW(monitor, &mut info) == 0 || GetWindowRect(h, &mut bounds) == 0 {
            return false;
        }
        crate::fullscreen::covers_monitor(
            [bounds.left, bounds.top, bounds.right, bounds.bottom],
            [
                info.rcMonitor.left,
                info.rcMonitor.top,
                info.rcMonitor.right,
                info.rcMonitor.bottom,
            ],
            IsZoomed(h) != 0,
        )
    }
    pub(super) unsafe fn refresh_fullscreen_pause(&mut self) {
        self.refresh_fullscreen_pause_at(
            windows_sys::Win32::System::SystemInformation::GetTickCount(),
        );
    }
    pub(super) unsafe fn refresh_fullscreen_pause_at(&mut self, at: u32) {
        let active = self.fullscreen_pause.enabled
            && self.benchmark.is_none()
            && self.foreground_is_fullscreen();
        let transition = self.fullscreen_pause.update(active, at);
        match transition {
            crate::fullscreen::Transition::Unchanged => {}
            crate::fullscreen::Transition::Enter => {
                self.fullscreen_panel_visible = IsWindowVisible(self.window) != 0;
                self.clear_tracking_events();
                self.cancel_peek();
                self.cancel_group_drag();
                // Dispose overlay windows too, including their native blur/composition resources.
                self.peek.take();
                if let Some(w) = self.overview.take() {
                    self.overview_list_visible = w.list_visible();
                    w.hide();
                }
                self.overview_context.clear();
                self.custom_renderers.clear();
                self.mini_order.clear();
                for preview in &mut self.previews {
                    preview.thumbnail.release();
                }
                SetPropW(
                    self.window,
                    windows_sys::core::w!("StageManager.FullscreenPaused"),
                    1usize as HANDLE,
                );
                SetPropW(
                    self.window,
                    windows_sys::core::w!("StageManager.PreviewResourcesReleased"),
                    1usize as HANDLE,
                );
                self.session.cancel_activation_checks();
                self.sync_activation_timer();
                for pending in self
                    .previews
                    .iter_mut()
                    .filter_map(|p| p.parking.as_mut())
                    .chain(self.parking_checks.values_mut())
                {
                    pending.deadline.pause();
                }
                KillTimer(self.window, 3);
                KillTimer(self.window, 4);
                ShowWindow(self.window, SW_HIDE);
                if let Some(dock) = &mut self.dock {
                    dock.release();
                }
                self.notice = "Fullscreen app active — SideStage temporarily paused.".into();
            }
            crate::fullscreen::Transition::Exit => {
                RemovePropW(
                    self.window,
                    windows_sys::core::w!("StageManager.FullscreenPaused"),
                );
                RemovePropW(
                    self.window,
                    windows_sys::core::w!("StageManager.PreviewResourcesReleased"),
                );
                // Do not enable user-paused tracking or override a recovery intervention.
                let mut failure = None;
                if self.session.healthy() && !self.tracking.blocked() {
                    if let Some(dock) = &mut self.dock {
                        let result = dock.reregister().and_then(|_| self.place_dock());
                        if let Err(error) = result {
                            failure = Some(error);
                        }
                    }
                    if !self.tracking.suspended() {
                        for preview in &mut self.previews {
                            if preview.identity.as_ref().is_some_and(platform::same_window)
                                && !platform::app_hidden(platform::hwnd(preview.source.handle))
                            {
                                if let Err(error) = preview.thumbnail.resume() {
                                    failure = Some(error);
                                }
                            }
                        }
                        self.resume_parking_work();
                    }
                }
                if self.auto_hide.enabled {
                    SetTimer(self.window, 4, 100, None);
                }
                if self.fullscreen_panel_visible {
                    ShowWindow(self.window, SW_SHOWNOACTIVATE);
                }
                self.notice = failure.unwrap_or_else(|| {
                    "Fullscreen pause ended; previous workspace preserved.".into()
                });
                self.layout();
            }
        }
    }
}
