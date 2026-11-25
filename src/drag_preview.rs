//! In-memory snapshot of the sidebar tile, used only while dragging; never captures repeatedly or saves a file.
use crate::platform::{self, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
struct State {
    bitmap: HBITMAP,
    width: i32,
    height: i32,
}
impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.bitmap);
        }
    }
}
pub struct Window {
    pub handle: HWND,
    state: Box<State>,
    origin: [i32; 2],
}
impl Window {
    pub unsafe fn new(owner: HWND, area: [i32; 4]) -> Result<Self, String> {
        let width = area[2] - area[0];
        let height = area[3] - area[1];
        if width <= 0 || height <= 0 {
            return Err("Dragged tile is outside the viewport".into());
        }
        let mut point = POINT {
            x: area[0],
            y: area[1],
        };
        ClientToScreen(owner, &mut point);
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Err(platform::err("Capture dragged tile"));
        }
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        if memory.is_null() || bitmap.is_null() {
            if !memory.is_null() {
                DeleteDC(memory);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            ReleaseDC(null_mut(), screen);
            return Err(platform::err("Allocate drag preview"));
        }
        let old = SelectObject(memory, bitmap);
        let captured = BitBlt(
            memory,
            0,
            0,
            width,
            height,
            screen,
            point.x,
            point.y,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(memory, old);
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        if captured == 0 {
            DeleteObject(bitmap);
            return Err(platform::err("Copy dragged tile"));
        }
        Self::from_bitmap(owner, [point.x, point.y], width, height, bitmap)
    }
    unsafe fn from_bitmap(
        owner: HWND,
        origin: [i32; 2],
        width: i32,
        height: i32,
        bitmap: HBITMAP,
    ) -> Result<Self, String> {
        let state = Box::new(State {
            bitmap,
            width,
            height,
        });
        let class = wide("StageManagerPrototype.DragPreview");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(platform::err("Register drag preview"));
        }
        let handle = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("Group drag preview").as_ptr(),
            WS_POPUP | WS_DISABLED,
            origin[0],
            origin[1],
            width,
            height,
            owner,
            null_mut(),
            instance,
            &*state as *const State as _,
        );
        if handle.is_null() {
            return Err(platform::err("Create drag preview"));
        }
        let result = Self {
            handle,
            state,
            origin,
        };
        if SetLayeredWindowAttributes(handle, 0, 210, LWA_ALPHA) == 0 {
            return Err(platform::err("Set drag preview opacity"));
        }
        Ok(result)
    }
    pub unsafe fn follow(&self, delta: [i32; 2]) {
        SetWindowPos(
            self.handle,
            HWND_TOPMOST,
            self.origin[0] + delta[0],
            self.origin[1] + delta[1],
            self.state.width,
            self.state.height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSIZE,
        );
        UpdateWindow(self.handle);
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
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATEANDEAT as isize,
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const State;
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            if !ptr.is_null() {
                let s = &*ptr;
                let memory = CreateCompatibleDC(dc);
                let old = SelectObject(memory, s.bitmap);
                BitBlt(dc, 0, 0, s.width, s.height, memory, 0, 0, SRCCOPY);
                SelectObject(memory, old);
                DeleteDC(memory);
                FrameRect(
                    dc,
                    &RECT {
                        left: 0,
                        top: 0,
                        right: s.width,
                        bottom: s.height,
                    },
                    GetStockObject(BLACK_BRUSH) as HBRUSH,
                );
            }
            EndPaint(h, &ps);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_visual_is_translucent_passive_and_owned_without_capturing_the_desktop() {
        unsafe {
            let bitmap = CreateBitmap(40, 30, 1, 32, null());
            assert!(!bitmap.is_null());
            let window = Window::from_bitmap(null_mut(), [100, 100], 40, 30, bitmap).unwrap();
            let required = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
            assert_eq!(
                GetWindowLongPtrW(window.handle, GWL_EXSTYLE) as u32 & required,
                required
            );
            assert_ne!(
                GetWindowLongPtrW(window.handle, GWL_STYLE) as u32 & WS_DISABLED,
                0
            );
            assert_eq!(
                SendMessageW(window.handle, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATEANDEAT as isize
            );
            assert_eq!(
                SendMessageW(window.handle, WM_NCHITTEST, 0, 0),
                HTTRANSPARENT as isize
            );
            let mut key = 0;
            let mut alpha = 0;
            let mut flags = 0;
            assert_ne!(
                GetLayeredWindowAttributes(window.handle, &mut key, &mut alpha, &mut flags),
                0
            );
            assert_eq!(alpha, 210);
            assert_eq!(flags, LWA_ALPHA);
            let handle = window.handle;
            drop(window);
            assert_eq!(IsWindow(handle), 0);
        }
    }
}
