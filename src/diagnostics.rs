//! Independent modeless diagnostics window; commands reuse sidebar actions.
use crate::{
    controls::*,
    platform::{self, wide},
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
struct State {
    visuals: crate::appearance::Style,
    font: HFONT,
    dpi: u32,
}
pub struct Window {
    pub handle: HWND,
    state: Box<RefCell<State>>,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("StageManagerPrototype.Diagnostics");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hIcon: platform::app_icon(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(platform::err("Register diagnostics"));
        }
        let state = Box::new(RefCell::new(State {
            visuals: crate::appearance::Style::new(false),
            font: null_mut(),
            dpi: 0,
        }));
        let dpi = GetDpiForWindow(owner).max(96) as f64 / 96.;
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
            &mut info,
        );
        let w = ((520. * dpi) as i32)
            .min(info.rcWork.right - info.rcWork.left - 24)
            .max(250);
        let h = ((580. * dpi) as i32)
            .min(info.rcWork.bottom - info.rcWork.top - 24)
            .max(300);
        let handle = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("SideStage — Diagnostics").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            info.rcWork.left + 12,
            info.rcWork.top + 12,
            w,
            h,
            owner,
            null_mut(),
            instance,
            &*state as *const RefCell<State> as _,
        );
        if handle.is_null() {
            return Err(platform::err("Create diagnostics"));
        }
        state.borrow_mut().visuals.attach(handle);
        Ok(Self { handle, state })
    }
    pub unsafe fn layout(&self) {
        if let Ok(mut s) = self.state.try_borrow_mut() {
            s.layout(self.handle);
        }
    }
    pub unsafe fn show(&self) {
        ShowWindow(
            self.handle,
            if IsIconic(self.handle) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        self.layout();
        SetForegroundWindow(self.handle);
    }
    pub unsafe fn update(&self, metrics: &str, status: &str, selected: &str) {
        for (id, text) in [
            (DIAG_METRICS, metrics),
            (DIAG_STATUS, status),
            (DIAG_SELECTED, selected),
        ] {
            let child = GetDlgItem(self.handle, id as i32);
            let mut old = vec![0u16; GetWindowTextLengthW(child).max(0) as usize + 1];
            let n = GetWindowTextW(child, old.as_mut_ptr(), old.len() as i32);
            if String::from_utf16_lossy(&old[..n.max(0) as usize]) != text {
                SetWindowTextW(child, wide(text).as_ptr());
            }
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
            if !self.state.borrow().font.is_null() {
                DeleteObject(self.state.borrow().font);
            }
        }
    }
}
impl State {
    unsafe fn layout(&mut self, h: HWND) {
        let dpi = GetDpiForWindow(h).max(96);
        let scale = dpi as f64 / 96.;
        let px = |n: i32| (n as f64 * scale).round() as i32;
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let w = (r.right - px(20)).max(20);
        let half = (w - px(6)) / 2;
        for (id, x, y, width, height) in [
            (SOURCE, px(10), 10, w, 220),
            (ADD, px(10), 42, half, 28),
            (REFRESH, px(16) + half, 42, half, 28),
            (DIAG_SELECTED, px(10), 82, w, 46),
            (BACKEND, px(10), 134, w, 160),
            (MODE, px(10), 170, w, 160),
            (APPLY, px(10), 206, half, 28),
            (RESTORE, px(16) + half, 206, half, 28),
            (REMOVE, px(10), 242, w, 28),
            (MONITOR, px(10), 278, w, 180),
            (DIAG_METRICS, px(10), 316, w, 60),
            (DIAG_STATUS, px(10), 384, w, 58),
            (DIAG_HELP, px(10), 454, w, 62),
        ] {
            MoveWindow(GetDlgItem(h, id as i32), x, px(y), width, px(height), 1);
        }
        if dpi != self.dpi || self.font.is_null() {
            let font = CreateFontW(
                -px(14),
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
            for id in [
                SOURCE,
                ADD,
                REFRESH,
                DIAG_SELECTED,
                BACKEND,
                MODE,
                APPLY,
                RESTORE,
                REMOVE,
                MONITOR,
                DIAG_METRICS,
                DIAG_STATUS,
                DIAG_HELP,
            ] {
                SendMessageW(GetDlgItem(h, id as i32), WM_SETFONT, font as usize, 1);
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            self.font = font;
            self.dpi = dpi;
        }
        // Controls are created after the hidden window; apply its cached font
        // even when that creation already established the same DPI.
        for id in [
            DIAG_SELECTED,
            BACKEND,
            MODE,
            APPLY,
            RESTORE,
            REMOVE,
            MONITOR,
            DIAG_METRICS,
            DIAG_STATUS,
            DIAG_HELP,
        ] {
            SendMessageW(GetDlgItem(h, id as i32), WM_SETFONT, self.font as usize, 1);
        }
    }
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(result) = crate::appearance::handle(h, msg, w, l) {
        return result;
    }
    if msg == WM_NCCREATE {
        SetWindowLongPtrW(
            h,
            GWLP_USERDATA,
            (*(l as *const CREATESTRUCTW)).lpCreateParams as isize,
        );
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        return DefWindowProcW(h, msg, w, l);
    }
    if msg == WM_CLOSE
        || (msg == WM_COMMAND && w & 0xffff == IDCANCEL as usize)
        || (msg == WM_KEYDOWN && w == 27)
    {
        ShowWindow(h, SW_HIDE);
        return 0;
    }
    if msg == WM_GETMINMAXINFO {
        let dpi = GetDpiForWindow(h).max(96) as f64 / 96.;
        let m = &mut *(l as *mut MINMAXINFO);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
        m.ptMinTrackSize.x = ((380. * dpi) as i32).min(info.rcWork.right - info.rcWork.left);
        m.ptMinTrackSize.y = ((570. * dpi) as i32).min(info.rcWork.bottom - info.rcWork.top);
        return 0;
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if !ptr.is_null() {
        match msg {
            WM_PAINT => {
                if let Ok(s) = (*ptr).try_borrow() {
                    let paint = s.visuals.begin();
                    let mut r = RECT::default();
                    GetClientRect(h, &mut r);
                    paint.opaque(r, s.visuals.panel());
                    paint.finish();
                }
                return 0;
            }
            WM_COMMAND => {
                let owner = GetWindow(h, GW_OWNER);
                PostMessageW(owner, WM_COMMAND, w, l);
                return 0;
            }
            WM_SIZE => {
                if let Ok(mut s) = (*ptr).try_borrow_mut() {
                    s.layout(h);
                }
                return 0;
            }
            WM_DPICHANGED => {
                let r = *(l as *const RECT);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                if let Ok(mut s) = (*ptr).try_borrow_mut() {
                    s.layout(h);
                }
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(h, msg, w, l)
}
