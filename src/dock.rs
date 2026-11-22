//! Shell-managed work-area reservation, released on stop/exit.
use crate::platform;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
pub const MESSAGE: u32 = WM_APP + 2;
pub struct Dock {
    window: HWND,
    registered: bool,
    last: RECT,
}
impl Dock {
    pub fn new(window: HWND) -> Result<Self, String> {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: window,
            uCallbackMessage: MESSAGE,
            ..Default::default()
        };
        if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
            return Err("Could not reserve sidebar work area".into());
        }
        Ok(Self {
            window,
            registered: true,
            last: RECT::default(),
        })
    }
    pub unsafe fn place(&mut self, monitor: HMONITOR, width: i32) -> Result<(), String> {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Err(platform::err("Read sidebar monitor"));
        }
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.window,
            uEdge: ABE_LEFT,
            rc: info.rcMonitor,
            ..Default::default()
        };
        let width = width.clamp(
            100,
            ((info.rcMonitor.right - info.rcMonitor.left) / 2).max(100),
        );
        data.rc.right = data.rc.left + width;
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
        data.rc.right = data.rc.left + width;
        if [data.rc.left, data.rc.top, data.rc.right, data.rc.bottom]
            != [
                self.last.left,
                self.last.top,
                self.last.right,
                self.last.bottom,
            ]
        {
            SHAppBarMessage(ABM_SETPOS, &mut data);
            self.last = data.rc;
        }
        let mut current = RECT::default();
        GetWindowRect(self.window, &mut current);
        if [current.left, current.top, current.right, current.bottom]
            != [
                self.last.left,
                self.last.top,
                self.last.right,
                self.last.bottom,
            ]
        {
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                self.last.left,
                self.last.top,
                self.last.right - self.last.left,
                self.last.bottom - self.last.top,
                SWP_NOACTIVATE,
            );
        }
        Ok(())
    }
}
impl Drop for Dock {
    fn drop(&mut self) {
        if self.registered {
            unsafe {
                let mut data = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: self.window,
                    ..Default::default()
                };
                SHAppBarMessage(ABM_REMOVE, &mut data);
            }
            self.registered = false;
        }
    }
}

/// Shell panel: no caption/taskbar entry, but retain an invisible resize frame.
pub fn window_styles() -> (u32, u32) {
    (
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN | WS_VSCROLL,
    )
}
#[cfg(test)]
mod shell_tests {
    use super::*;
    #[test]
    fn panel_stays_out_of_app_switching_without_caption_buttons() {
        let (ex, style) = window_styles();
        assert_eq!(ex & WS_EX_APPWINDOW, 0);
        assert_eq!(ex & (WS_EX_LAYERED | WS_EX_TRANSPARENT), 0);
        assert_ne!(ex & WS_EX_TOOLWINDOW, 0);
        assert_ne!(ex & WS_EX_TOPMOST, 0);
        assert_eq!(
            style & (WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX),
            0
        );
        assert_ne!(style & WS_THICKFRAME, 0);
    }
}
