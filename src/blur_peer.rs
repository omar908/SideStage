//! Non-interactive blur peer behind the flyout, avoiding child-control clipping gaps.
use crate::{
    appearance::Style,
    platform::{self, wide},
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
pub struct Window {
    pub handle: HWND,
    _style: Box<RefCell<Style>>,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("StageManagerPrototype.FlyoutBlurPeer");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(platform::err("Register flyout blur peer"));
        }
        let style = Box::new(RefCell::new(Style::new(true)));
        let handle = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("Flyout background").as_ptr(),
            WS_POPUP | WS_DISABLED,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            instance,
            &*style as *const RefCell<Style> as _,
        );
        if handle.is_null() {
            return Err(platform::err("Create flyout blur peer"));
        }
        style.borrow_mut().attach(handle);
        Ok(Self {
            handle,
            _style: style,
        })
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
        }
    }
}
pub unsafe fn place(handle: HWND, foreground: HWND, show: bool) {
    let mut rect = RECT::default();
    if GetWindowRect(foreground, &mut rect) == 0 {
        return;
    }
    // Both are owned by the sidebar: the peer can remain immediately below the flyout.
    SetWindowPos(
        handle,
        foreground,
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
        SWP_NOACTIVATE | SWP_NOOWNERZORDER | if show { SWP_SHOWWINDOW } else { 0 },
    );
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
    if msg == WM_NCHITTEST {
        return HTTRANSPARENT as isize;
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<Style>;
    if msg == WM_PAINT && !ptr.is_null() {
        if let Ok(style) = (*ptr).try_borrow() {
            let paint = style.begin();
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            paint.whole_backing(r, style.panel());
            paint.finish(&[]);
        }
        return 0;
    }
    DefWindowProcW(h, msg, w, l)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_blur_peer_never_accepts_activation_or_pointer_input() {
        unsafe {
            let peer = Window::new(null_mut()).unwrap();
            assert_ne!(
                GetWindowLongPtrW(peer.handle, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE,
                0
            );
            assert_ne!(
                GetWindowLongPtrW(peer.handle, GWL_STYLE) as u32 & WS_DISABLED,
                0
            );
            assert_eq!(
                SendMessageW(peer.handle, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATE as isize
            );
            assert_eq!(
                SendMessageW(peer.handle, WM_NCHITTEST, 0, 0),
                HTTRANSPARENT as isize
            );
            assert_eq!(IsWindowVisible(peer.handle), 0);
        }
    }
}
