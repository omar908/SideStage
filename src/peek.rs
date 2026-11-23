//! Non-activating preview overlay; all opening goes through the sidebar action.
use crate::{
    appearance::Style,
    detail_preview::DetailPreview,
    platform,
    preview::Backend,
    spatial_model::{self, Member, Rect},
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};
pub const OPEN: u32 = WM_APP + 10;
struct State {
    owner: HWND,
    visuals: Style,
    detail: DetailPreview,
    member: Option<Member>,
    backend: Backend,
    font: HFONT,
    action: Option<spatial_model::Request>,
}
pub struct Window {
    pub handle: HWND,
    state: Box<RefCell<State>>,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let instance = GetModuleHandleW(null());
        let class = platform::wide("StageManagerPrototype.HoverPeek");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: class.as_ptr(),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(platform::err("Register hover peek"));
        }
        let state = Box::new(RefCell::new(State {
            owner,
            visuals: Style::new(true),
            detail: DetailPreview::default(),
            member: None,
            backend: Backend::Dwm,
            font: null_mut(),
            action: None,
        }));
        let handle = CreateWindowExW(
            window_styles(),
            class.as_ptr(),
            platform::wide("Window preview").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            instance,
            &*state as *const RefCell<State> as _,
        );
        if handle.is_null() {
            return Err(platform::err("Create hover peek"));
        }
        state.borrow_mut().visuals.attach(handle);
        Ok(Self { handle, state })
    }
    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.handle) != 0
    }
    pub unsafe fn contains(&self, p: POINT) -> bool {
        let mut r = RECT::default();
        self.visible()
            && GetWindowRect(self.handle, &mut r) != 0
            && spatial_model::contains([r.left, r.top, r.right, r.bottom], p.x, p.y)
    }
    pub unsafe fn show(
        &self,
        member: Member,
        backend: Backend,
        anchor: Rect,
    ) -> Result<(), String> {
        let r = RECT {
            left: anchor[0],
            top: anchor[1],
            right: anchor[2],
            bottom: anchor[3],
        };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return Err(platform::err("Read peek monitor"));
        }
        let scale = GetDpiForWindow(self.state.borrow().owner).max(96) as f64 / 96.;
        let bounds = spatial_model::flyout_bounds(
            anchor,
            [
                info.rcWork.left,
                info.rcWork.top,
                info.rcWork.right,
                info.rcWork.bottom,
            ],
            ((760. * scale) as i32, (520. * scale) as i32),
            (8. * scale) as i32,
        );
        {
            let mut s = self.state.borrow_mut();
            s.member = Some(member);
            s.backend = backend;
            s.action = None;
        }
        SetWindowPos(
            self.handle,
            HWND_TOPMOST,
            bounds[0],
            bounds[1],
            bounds[2] - bounds[0],
            bounds[3] - bounds[1],
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        self.state.borrow_mut().layout(self.handle);
        Ok(())
    }
    pub unsafe fn hide(&self) {
        KillTimer(self.handle, 1);
        let mut s = self.state.borrow_mut();
        s.detail.clear();
        s.member = None;
        ShowWindow(self.handle, SW_HIDE);
    }
    pub fn take_action(&self) -> Option<spatial_model::Request> {
        self.state.borrow_mut().action.take()
    }
}
pub fn window_styles() -> u32 {
    WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            self.state.borrow_mut().detail.clear();
            DestroyWindow(self.handle);
            let font = self.state.borrow().font;
            if !font.is_null() {
                DeleteObject(font);
            }
        }
    }
}
impl State {
    unsafe fn layout(&mut self, h: HWND) {
        let scale = GetDpiForWindow(h).max(96) as f64 / 96.;
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let font = CreateFontW(
            -(14. * scale) as i32,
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
            platform::wide("Segoe UI").as_ptr(),
        );
        if !self.font.is_null() {
            DeleteObject(self.font);
        }
        self.font = font;
        self.detail.update(
            h,
            self.backend,
            self.member.as_ref(),
            [4, 4, r.right - 4, r.bottom - 4],
            scale,
            IsWindowVisible(h) != 0,
        );
        if self.backend == Backend::Wgc && self.member.is_some() {
            SetTimer(h, 1, 100, None);
        } else {
            KillTimer(h, 1);
        }
        InvalidateRect(h, null(), 0);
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
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as isize;
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return DefWindowProcW(h, msg, w, l);
    }
    let Ok(mut s) = (*ptr).try_borrow_mut() else {
        return DefWindowProcW(h, msg, w, l);
    };
    match msg {
        WM_SIZE | WM_DPICHANGED => {
            s.layout(h);
            0
        }
        WM_PAINT => {
            let paint = s.visuals.begin();
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            paint.whole_backing(r, s.visuals.panel());
            SelectObject(paint.dc, s.font);
            SetBkMode(paint.dc, TRANSPARENT as i32);
            let opaque = s
                .detail
                .paint(&paint, &s.visuals)
                .into_iter()
                .collect::<Vec<_>>();
            paint.finish(&opaque);
            0
        }
        WM_TIMER => {
            InvalidateRect(h, null(), 0);
            0
        }
        WM_LBUTTONUP => {
            if let Some(m) = &s.member {
                s.action = Some(spatial_model::Request {
                    action: crate::spatial::OPEN_ONLY,
                    handle: m.handle,
                    token: m.token,
                });
                PostMessageW(s.owner, OPEN, 0, 0);
            }
            0
        }
        WM_RBUTTONUP | WM_CLOSE => {
            s.detail.clear();
            s.member = None;
            KillTimer(h, 1);
            ShowWindow(h, SW_HIDE);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_overlay_refuses_activation_and_clicks_keep_identity_for_shared_open_only() {
        unsafe {
            let before = GetForegroundWindow();
            let window = Window::new(null_mut()).unwrap();
            assert_eq!(
                SendMessageW(window.handle, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATE as isize
            );
            assert_eq!(GetForegroundWindow(), before);
            window.state.borrow_mut().member = Some(Member {
                handle: 42,
                token: 123,
                title: "Fixture".into(),
                frame: [0, 0, 800, 600],
                focused: false,
                ready: false,
            });
            SendMessageW(window.handle, WM_LBUTTONUP, 0, 0);
            let action = window.take_action().unwrap();
            assert_eq!(
                (action.action, action.handle, action.token),
                (crate::spatial::OPEN_ONLY, 42, 123)
            );
            window.hide();
            assert!(window.state.borrow().member.is_none());
            assert_eq!(IsWindowVisible(window.handle), 0);
        }
    }
    #[test]
    fn peek_is_a_passive_tool_window_without_taskbar_or_activation_styles() {
        let style = window_styles();
        assert_ne!(style & WS_EX_NOACTIVATE, 0);
        assert_ne!(style & WS_EX_TOOLWINDOW, 0);
        assert_eq!(
            style & (WS_EX_APPWINDOW | WS_EX_TRANSPARENT | WS_EX_LAYERED),
            0
        );
    }
}
