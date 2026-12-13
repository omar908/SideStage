//! Reuse Add all once, then park the managed workspace after verified collection.
use super::*;
pub(super) const MESSAGE: u32 = WM_APP + 31;
const TIMER: usize = 9;
impl App {
    pub(super) unsafe fn cancel_startup_collection(&mut self) {
        self.startup_flow.cancel();
        self.startup_targets.clear();
        KillTimer(self.window, TIMER);
    }
    unsafe fn poll_startup_collection(&mut self) {
        let safe = !self.fullscreen_pause.paused
            && self.tracking.enabled()
            && self.session.healthy()
            && !self.previews.iter().any(|p| p.presented);
        let ready = self.pending_minimize.is_empty()
            && self.parking_checks.is_empty()
            && self.startup_targets.iter().all(|(handle, ticket)| {
                !ticket.valid()
                    || self.previews.iter().any(|p| {
                        p.source.handle == *handle
                            && p.parking.is_none()
                            && p.identity.as_ref().is_some_and(platform::same_window)
                    })
            });
        match self.startup_flow.poll(
            windows_sys::Win32::System::SystemInformation::GetTickCount64(),
            ready,
            safe,
        ) {
            crate::startup::Step::ShowDesktop => {
                self.startup_targets.clear();
                KillTimer(self.window, TIMER);
                if let Err(e) = self.park_desktop_workspace() {
                    self.show_error(e);
                } else {
                    self.notice = "Open windows collected; desktop shown.".into();
                }
                self.desktop_return = None;
                self.layout();
            }
            crate::startup::Step::TimedOut => {
                self.cancel_startup_collection();
                self.notice="Startup collection did not finish; use the sidebar to continue. Recovery remains available.".into();
                self.sync_diagnostics();
            }
            crate::startup::Step::Idle => self.cancel_startup_collection(),
            crate::startup::Step::Wait => {}
        }
    }
}
pub(super) unsafe fn handle(ptr: *const RefCell<App>, h: HWND, msg: u32, w: WPARAM) -> bool {
    if msg == WM_TIMER && w == TIMER {
        if let Ok(mut app) = (*ptr).try_borrow_mut() {
            app.poll_startup_collection();
        }
        return true;
    }
    if msg != MESSAGE {
        return false;
    }
    {
        let Ok(mut app) = (*ptr).try_borrow_mut() else {
            PostMessageW(h, MESSAGE, 0, 0);
            return true;
        };
        let safe = !app.fullscreen_pause.paused
            && app.tracking.enabled()
            && app.hotkey
            && app.session.healthy();
        let enabled = app.add_all_on_startup;
        if !app.startup_flow.claim(enabled, safe) {
            return true;
        }
        app.startup_targets = platform::windows()
            .into_iter()
            .filter(|c| !app.user_excluded(c.handle) && IsIconic(platform::hwnd(c.handle)) == 0)
            .filter_map(|c| custom_ui::SelectionTicket::new(c.handle).map(|t| (c.handle, t)))
            .collect();
        if app.startup_targets.is_empty() {
            return true;
        }
    }
    let started = request_show_desktop(ptr, h);
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        if started {
            app.startup_flow
                .collecting(windows_sys::Win32::System::SystemInformation::GetTickCount64());
            SetTimer(h, TIMER, 100, None);
        } else {
            app.cancel_startup_collection();
        }
    }
    true
}
