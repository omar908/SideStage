//! Modeless update status/actions. The sidebar owns the single action path.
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
    UI::{
        HiDpi::*,
        Input::KeyboardAndMouse::{EnableWindow, SetFocus},
        WindowsAndMessaging::*,
    },
};
const STATUS: i32 = 10;
struct State {
    owner: HWND,
    visuals: crate::appearance::Style,
    font: HFONT,
}
pub struct Window {
    pub handle: HWND,
    state: Box<RefCell<State>>,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("StageManagerPrototype.Updates");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: GetModuleHandleW(null()),
            hIcon: platform::app_icon(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(platform::err("Register update window"));
        }
        let state = Box::new(RefCell::new(State {
            owner,
            visuals: crate::appearance::Style::new(false),
            font: null_mut(),
        }));
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
            &mut info,
        );
        let scale = GetDpiForWindow(owner).max(96) as f64 / 96.;
        let h = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide("SideStage — Updates").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            info.rcWork.left + 12,
            info.rcWork.top + 12,
            ((540. * scale) as i32).min(info.rcWork.right - info.rcWork.left - 24),
            ((390. * scale) as i32).min(info.rcWork.bottom - info.rcWork.top - 24),
            owner,
            null_mut(),
            wc.hInstance,
            &*state as *const RefCell<State> as _,
        );
        if h.is_null() {
            return Err(platform::err("Create update window"));
        }
        for (id, class, label, style) in [
            (
                STATUS,
                windows_sys::core::w!("EDIT"),
                "Checking for updates…",
                WS_TABSTOP
                    | WS_VSCROLL
                    | ES_MULTILINE as u32
                    | ES_READONLY as u32
                    | ES_AUTOVSCROLL as u32,
            ),
            (
                UPDATE_CHECK as i32,
                windows_sys::core::w!("BUTTON"),
                "Check for updates",
                WS_TABSTOP,
            ),
            (
                UPDATE_INSTALL as i32,
                windows_sys::core::w!("BUTTON"),
                "Install and restart…",
                WS_TABSTOP,
            ),
            (
                UPDATE_RELEASES as i32,
                windows_sys::core::w!("BUTTON"),
                "Open GitHub releases",
                WS_TABSTOP,
            ),
        ] {
            if CreateWindowExW(
                0,
                class,
                wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                1,
                1,
                h,
                id as usize as HMENU,
                wc.hInstance,
                null(),
            )
            .is_null()
            {
                DestroyWindow(h);
                return Err(platform::err("Create update control"));
            }
        }
        state.borrow_mut().visuals.attach(h);
        let w = Self { handle: h, state };
        w.state.borrow_mut().layout(h);
        Ok(w)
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
        SetForegroundWindow(self.handle);
        SetFocus(GetDlgItem(self.handle, UPDATE_CHECK as i32));
    }
    pub unsafe fn update(&self, status: &str, busy: bool, available: bool) {
        let text=format!("SideStage {}\r\n\r\n{status}\r\n\r\nUpdates are verified with the project's update key. Windows publisher signing is not included; Windows warnings may still appear.",crate::updater::CURRENT);
        let control = GetDlgItem(self.handle, STATUS);
        let mut old = vec![0u16; GetWindowTextLengthW(control).max(0) as usize + 1];
        let n = GetWindowTextW(control, old.as_mut_ptr(), old.len() as i32);
        if String::from_utf16_lossy(&old[..n.max(0) as usize]) != text {
            SetWindowTextW(control, wide(&text).as_ptr());
        }
        EnableWindow(
            GetDlgItem(self.handle, UPDATE_CHECK as i32),
            i32::from(!busy),
        );
        EnableWindow(
            GetDlgItem(self.handle, UPDATE_INSTALL as i32),
            i32::from(!busy && available),
        );
    }
}
impl State {
    unsafe fn layout(&mut self, h: HWND) {
        let scale = GetDpiForWindow(h).max(96) as f64 / 96.;
        let px = |v: f64| (v * scale).round() as i32;
        let font = CreateFontW(
            -px(14.),
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            DEFAULT_QUALITY as u32,
            DEFAULT_PITCH as u32,
            wide("Segoe UI").as_ptr(),
        );
        let old = self.font;
        self.font = font;
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        for id in [
            STATUS,
            UPDATE_CHECK as i32,
            UPDATE_INSTALL as i32,
            UPDATE_RELEASES as i32,
        ] {
            SendMessageW(GetDlgItem(h, id), WM_SETFONT, font as usize, 1);
        }
        MoveWindow(
            GetDlgItem(h, STATUS),
            px(12.),
            px(12.),
            (r.right - px(24.)).max(1),
            (r.bottom - px(150.)).max(1),
            1,
        );
        for (n, id) in [UPDATE_CHECK, UPDATE_INSTALL, UPDATE_RELEASES]
            .iter()
            .enumerate()
        {
            MoveWindow(
                GetDlgItem(h, *id as i32),
                px(12.),
                r.bottom - px(126. - n as f64 * 40.),
                (r.right - px(24.)).max(1),
                px(32.),
                1,
            );
        }
        if !old.is_null() {
            DeleteObject(old);
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
            let f = self.state.borrow().font;
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_COMMAND && w & 0xffff == IDCANCEL as usize {
        ShowWindow(h, SW_HIDE);
        return 0;
    }
    if msg == WM_GETMINMAXINFO {
        let scale = GetDpiForWindow(h).max(96) as f64 / 96.;
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
            let limits = &mut *(l as *mut MINMAXINFO);
            limits.ptMinTrackSize.x = ((320. * scale) as i32)
                .min(info.rcWork.right - info.rcWork.left - 24)
                .max(1);
            limits.ptMinTrackSize.y = ((320. * scale) as i32)
                .min(info.rcWork.bottom - info.rcWork.top - 24)
                .max(1);
        }
        return 0;
    }
    if msg == WM_NCCREATE {
        let create = &*(l as *const CREATESTRUCTW);
        SetWindowLongPtrW(h, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    if let Some(result) = crate::appearance::paint_solid(h, h, msg, w) {
        return result;
    }
    if let Some(result) = crate::appearance::handle(h, msg, w, l) {
        return result;
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if !ptr.is_null() {
        match msg {
            WM_SIZE | WM_DPICHANGED => {
                if let Ok(mut s) = (*ptr).try_borrow_mut() {
                    s.layout(h);
                }
                return 0;
            }
            WM_COMMAND if ((w >> 16) & 0xffff) == BN_CLICKED as usize => {
                let id = w & 0xffff;
                if [UPDATE_CHECK, UPDATE_INSTALL, UPDATE_RELEASES].contains(&id) {
                    if let Ok(s) = (*ptr).try_borrow() {
                        PostMessageW(s.owner, WM_COMMAND, id, 0);
                    }
                    return 0;
                }
            }
            WM_CLOSE => {
                ShowWindow(h, SW_HIDE);
                return 0;
            }
            WM_KEYDOWN if w == 27 => {
                ShowWindow(h, SW_HIDE);
                return 0;
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
            }
            _ => {}
        }
    }
    DefWindowProcW(h, msg, w, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_controls_disable_during_work_and_errors_allow_retry() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            w.update("Checking", true, false);
            assert_eq!(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(
                    w.handle,
                    UPDATE_CHECK as i32
                )),
                0
            );
            assert_eq!(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(
                    w.handle,
                    UPDATE_INSTALL as i32
                )),
                0
            );
            w.update("Available", false, true);
            assert_ne!(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(
                    w.handle,
                    UPDATE_INSTALL as i32
                )),
                0
            );
            w.update("Offline", false, false);
            assert_ne!(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(
                    w.handle,
                    UPDATE_CHECK as i32
                )),
                0
            );
            assert_eq!(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(
                    w.handle,
                    UPDATE_INSTALL as i32
                )),
                0
            );
            assert_ne!(
                GetWindowLongPtrW(GetDlgItem(w.handle, STATUS), GWL_STYLE) as u32
                    & ES_READONLY as u32,
                0
            );
        }
    }
}
