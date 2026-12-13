//! Shell-managed work-area reservation, released on stop/exit.
use crate::platform;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
pub const MESSAGE: u32 = WM_APP + 2;
pub fn shell_restarted_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(windows_sys::core::w!("TaskbarCreated")) })
}
fn reservation_present(side: crate::panel_geometry::Side, strip: RECT, work: RECT) -> bool {
    match side {
        crate::panel_geometry::Side::Left => work.left >= strip.right,
        crate::panel_geometry::Side::Right => work.right <= strip.left,
    }
}
pub struct Dock {
    window: HWND,
    registered: bool,
    last: RECT,
    last_side: Option<crate::panel_geometry::Side>,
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
            last_side: None,
        })
    }
    /// Release desktop space while retaining the dock object and user preferences.
    pub unsafe fn release(&mut self) {
        if self.registered {
            let mut data = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: self.window,
                ..Default::default()
            };
            SHAppBarMessage(ABM_REMOVE, &mut data);
        }
        self.registered = false;
        self.last_side = None;
        self.last = RECT::default();
    }
    /// Re-register after Explorer restarts or loses an appbar lease.
    pub unsafe fn reregister(&mut self) -> Result<(), String> {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.window,
            uCallbackMessage: MESSAGE,
            ..Default::default()
        };
        if self.registered {
            SHAppBarMessage(ABM_REMOVE, &mut data);
        }
        self.registered = false;
        self.last_side = None;
        self.last = RECT::default();
        if SHAppBarMessage(ABM_NEW, &mut data) == 0 {
            return Err("Windows could not re-register the sidebar desktop reservation".into());
        }
        self.registered = true;
        Ok(())
    }
    pub unsafe fn has_reservation(&self) -> bool {
        let Some(side) = self.last_side else {
            return false;
        };
        if !self.registered {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST),
            &mut info,
        ) != 0
            && reservation_present(side, self.last, info.rcWork)
    }
    /// Accepted UX: the full configured strip is reserved desktop space and
    /// is the hover target. Keep it stable while the one-pixel hint expands
    /// into the overlay; it is independent of the painted window footprint.
    pub fn hover_bounds(&self) -> Option<crate::spatial_model::Rect> {
        self.last_side.map(|_| {
            [
                self.last.left,
                self.last.top,
                self.last.right,
                self.last.bottom,
            ]
        })
    }
    pub unsafe fn place(
        &mut self,
        monitor: HMONITOR,
        width: i32,
        reserved: Option<i32>,
        side: crate::panel_geometry::Side,
    ) -> Result<(), String> {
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
            uEdge: if side == crate::panel_geometry::Side::Left {
                ABE_LEFT
            } else {
                ABE_RIGHT
            },
            rc: info.rcMonitor,
            ..Default::default()
        };
        let (displayed, width) =
            panel_widths(width, reserved, info.rcMonitor.right - info.rcMonitor.left);
        let strip = side.strip(
            [data.rc.left, data.rc.top, data.rc.right, data.rc.bottom],
            width,
        );
        data.rc = RECT {
            left: strip[0],
            top: strip[1],
            right: strip[2],
            bottom: strip[3],
        };
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
        let strip = side.strip(
            [data.rc.left, data.rc.top, data.rc.right, data.rc.bottom],
            width,
        );
        data.rc = RECT {
            left: strip[0],
            top: strip[1],
            right: strip[2],
            bottom: strip[3],
        };
        if self.last_side != Some(side)
            || [data.rc.left, data.rc.top, data.rc.right, data.rc.bottom]
                != [
                    self.last.left,
                    self.last.top,
                    self.last.right,
                    self.last.bottom,
                ]
        {
            if SHAppBarMessage(ABM_SETPOS, &mut data) == 0 {
                return Err("Windows could not reserve the sidebar desktop area".into());
            }
            self.last = data.rc;
            self.last_side = Some(side);
        }
        let a = side.strip(
            [
                self.last.left,
                self.last.top,
                self.last.right,
                self.last.bottom,
            ],
            displayed,
        );
        let visible = RECT {
            left: a[0],
            top: a[1],
            right: a[2],
            bottom: a[3],
        };
        let mut current = RECT::default();
        GetWindowRect(self.window, &mut current);
        if [current.left, current.top, current.right, current.bottom]
            != [visible.left, visible.top, visible.right, visible.bottom]
        {
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                visible.left,
                visible.top,
                visible.right - visible.left,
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

fn panel_widths(width: i32, reserved: Option<i32>, monitor_width: i32) -> (i32, i32) {
    let displayed = width.clamp(1, (monitor_width / 2).max(1));
    (
        displayed,
        reserved
            .unwrap_or(displayed)
            .clamp(1, (monitor_width / 2).max(1)),
    )
}

/// Shell panel: no caption/taskbar entry, but resize through explicit non-client hit testing.
pub fn window_styles() -> (u32, u32) {
    (
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        WS_POPUP | WS_CLIPCHILDREN | WS_VSCROLL,
    )
}
#[cfg(test)]
mod shell_tests {
    use super::*;
    #[test]
    fn auto_hide_overlay_and_edge_keep_the_same_reservation_across_scaling() {
        for scale in [1., 1.5, 2.25, 3.] {
            let edge = crate::panel_geometry::Target::default().pixels(scale);
            let expanded = (260. * scale) as i32;
            let monitor = (1920. * scale) as i32;
            assert_eq!(panel_widths(expanded, None, monitor), (expanded, expanded));
            assert_eq!(
                panel_widths(expanded, Some(edge), monitor),
                (expanded, edge)
            );
            assert_eq!(panel_widths(1, Some(edge), monitor), (1, edge));
        }
        assert_eq!(panel_widths(9000, Some(3), 800), (400, 3));
    }
    #[test]
    fn lost_reservation_is_detected_on_both_edges_and_negative_origins() {
        use crate::panel_geometry::Side;
        for left in [-1920, 0, 1920] {
            for width in [1, 3, 72, 260, 585] {
                let monitor = RECT {
                    left,
                    top: 0,
                    right: left + 1920,
                    bottom: 1080,
                };
                let left_strip = RECT {
                    right: left + width,
                    ..monitor
                };
                let left_work = RECT {
                    left: left + width,
                    ..monitor
                };
                assert!(reservation_present(Side::Left, left_strip, left_work));
                assert!(!reservation_present(Side::Left, left_strip, monitor));
                let right_strip = RECT {
                    left: monitor.right - width,
                    ..monitor
                };
                let right_work = RECT {
                    right: monitor.right - width,
                    ..monitor
                };
                assert!(reservation_present(Side::Right, right_strip, right_work));
                assert!(!reservation_present(Side::Right, right_strip, monitor));
            }
        }
    }
    #[test]
    fn shell_restart_message_has_a_stable_registered_id() {
        let id = shell_restarted_message();
        assert!(id >= 0xc000);
        assert_eq!(id, shell_restarted_message());
    }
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
        assert_eq!(style & WS_THICKFRAME, 0);
    }
}
