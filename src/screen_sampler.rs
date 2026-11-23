//! A short-lived foreground screen sampler; pixels remain in memory only.
use crate::platform::{self, wide};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, SetFocus,
        },
        WindowsAndMessaging::*,
    },
};
struct State {
    dc: HDC,
    origin: POINT,
    done: Option<Option<u32>>,
    pressed: bool,
    error: Option<String>,
}
unsafe fn sample_pixel(dc: HDC, origin: POINT, point: POINT) -> Result<u32, String> {
    let c = GetPixel(dc, point.x - origin.x, point.y - origin.y);
    if c == CLR_INVALID {
        return Err("The selected screen pixel could not be read. Please try again.".into());
    }
    Ok(((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255))
}
pub unsafe fn sample(owner: HWND) -> Result<Option<u32>, String> {
    let origin = POINT {
        x: GetSystemMetrics(SM_XVIRTUALSCREEN),
        y: GetSystemMetrics(SM_YVIRTUALSCREEN),
    };
    let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    let screen = GetDC(null_mut());
    if screen.is_null() {
        return Err(platform::err("Read screen"));
    }
    let dc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, width, height);
    if dc.is_null() || bitmap.is_null() {
        if !dc.is_null() {
            DeleteDC(dc);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        ReleaseDC(null_mut(), screen);
        return Err(platform::err("Create screen sample"));
    }
    let old = SelectObject(dc, bitmap);
    let copied = BitBlt(
        dc,
        0,
        0,
        width,
        height,
        screen,
        origin.x,
        origin.y,
        SRCCOPY | CAPTUREBLT,
    );
    ReleaseDC(null_mut(), screen);
    if copied == 0 {
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        return Err(platform::err("Copy screen sample"));
    }
    let instance = GetModuleHandleW(null());
    let class = wide("StageManagerPrototype.ScreenSampler");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        lpszClassName: class.as_ptr(),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_CROSS),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let state = Box::new(RefCell::new(State {
        dc,
        origin,
        done: None,
        pressed: false,
        error: None,
    }));
    let h = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        class.as_ptr(),
        wide("Pick a screen color — Escape cancels").as_ptr(),
        WS_POPUP,
        origin.x,
        origin.y,
        width,
        height,
        owner,
        null_mut(),
        instance,
        &*state as *const RefCell<State> as _,
    );
    let result = if h.is_null() {
        Err(platform::err("Create screen picker"))
    } else {
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        SetFocus(h);
        SetCapture(h);
        SetTimer(h, 1, 30, None);
        let mut msg = MSG::default();
        let mut quit = None;
        while state.borrow().done.is_none() {
            let code = GetMessageW(&mut msg, null_mut(), 0, 0);
            if code <= 0 {
                if code == 0 {
                    quit = Some(msg.wParam);
                }
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        KillTimer(h, 1);
        if GetCapture() == h {
            ReleaseCapture();
        }
        DestroyWindow(h);
        if let Some(code) = quit {
            PostQuitMessage(code as i32);
        }
        let mut s = state.borrow_mut();
        if let Some(error) = s.error.take() {
            Err(error)
        } else {
            Ok(s.done.flatten())
        }
    };
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    result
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
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return DefWindowProcW(h, msg, w, l);
    }
    let Ok(mut s) = (*ptr).try_borrow_mut() else {
        return 0;
    };
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let r = ps.rcPaint;
            BitBlt(
                dc,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                s.dc,
                r.left,
                r.top,
                SRCCOPY,
            );
            EndPaint(h, &ps);
            0
        }
        WM_LBUTTONDOWN => {
            s.pressed = true;
            0
        }
        WM_LBUTTONUP if s.pressed => {
            let mut p = POINT::default();
            if GetCursorPos(&mut p) != 0 {
                match sample_pixel(s.dc, s.origin, p) {
                    Ok(color) => s.done = Some(Some(color)),
                    Err(error) => {
                        s.error = Some(error);
                        s.done = Some(None);
                    }
                }
            } else {
                s.error = Some(platform::err("Read pointer position"));
                s.done = Some(None);
            }
            0
        }
        WM_CLOSE | WM_RBUTTONUP => {
            s.done = Some(None);
            0
        }
        WM_KEYDOWN if w == 0x1b => {
            s.done = Some(None);
            0
        }
        WM_TIMER if GetAsyncKeyState(0x1b) as u16 & 0x8000 != 0 => {
            s.done = Some(None);
            0
        }
        _ => {
            drop(s);
            DefWindowProcW(h, msg, w, l)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sampled_pixel_uses_screen_origin_and_preserves_rgb() {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: 2,
                    biHeight: -2,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bitmap.is_null());
            let old = SelectObject(dc, bitmap);
            std::ptr::copy_nonoverlapping(
                [0x123456u32, 0xaabbcc, 0x010203, 0xff00ff].as_ptr(),
                bits as *mut u32,
                4,
            );
            let origin = POINT { x: -1920, y: -500 };
            assert_eq!(
                sample_pixel(dc, origin, POINT { x: -1920, y: -500 }).unwrap(),
                0x123456
            );
            assert_eq!(
                sample_pixel(dc, origin, POINT { x: -1919, y: -499 }).unwrap(),
                0xff00ff
            );
            assert!(sample_pixel(dc, origin, POINT { x: -1910, y: -490 }).is_err());
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
        }
    }
    #[test]
    fn startup_and_click_activation_do_not_silently_cancel_selection() {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide("StageManagerPrototype.SamplerActivationTest");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let state = Box::new(RefCell::new(State {
                dc: null_mut(),
                origin: POINT::default(),
                done: None,
                pressed: false,
                error: None,
            }));
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                null_mut(),
                null_mut(),
                instance,
                &*state as *const RefCell<State> as _,
            );
            assert!(!h.is_null());
            SendMessageW(h, WM_ACTIVATE, WA_INACTIVE as usize, 0);
            SendMessageW(h, WM_LBUTTONUP, 0, 0);
            assert_eq!(state.borrow().done, None);
            SendMessageW(h, WM_KEYDOWN, 0x1b, 0);
            assert_eq!(state.borrow().done, Some(None));
            DestroyWindow(h);
        }
    }
}
