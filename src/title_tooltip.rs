//! Reusable native full-text tips; section and window tips share timing and DPI styling.
use crate::platform::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};
pub unsafe fn configure(tip: HWND, dpi: u32) {
    SendMessageW(tip, TTM_SETDELAYTIME, TTDT_INITIAL as usize, 0);
    SendMessageW(tip, TTM_SETDELAYTIME, TTDT_RESHOW as usize, 0);
    SendMessageW(tip, TTM_SETDELAYTIME, TTDT_AUTOPOP as usize, 15000);
    SendMessageW(
        tip,
        TTM_SETMAXTIPWIDTH,
        0,
        (320. * dpi as f64 / 96.).round() as isize,
    );
    let p = (10. * dpi as f64 / 96.).round() as i32;
    let margin = RECT {
        left: p,
        top: p,
        right: p,
        bottom: p,
    };
    SendMessageW(tip, TTM_SETMARGIN, 0, &margin as *const _ as isize);
}
#[derive(Default)]
pub struct Tip {
    handle: HWND,
    owner: HWND,
    text: Vec<u16>,
    active: bool,
    dpi: u32,
}
impl Tip {
    fn info(&self) -> TTTOOLINFOW {
        TTTOOLINFOW {
            cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
            uFlags: TTF_TRACK | TTF_TRANSPARENT,
            hwnd: self.owner,
            uId: 1,
            lpszText: self.text.as_ptr() as _,
            ..Default::default()
        }
    }
    pub unsafe fn show(&mut self, owner: HWND, text: &str) {
        if text.is_empty() {
            self.hide();
            return;
        }
        if self.handle.is_null() {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_WIN95_CLASSES,
            });
            self.owner = owner;
            self.text = wide(text);
            self.handle = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                windows_sys::core::w!("tooltips_class32"),
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX | TTS_BALLOON,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if self.handle.is_null() {
                return;
            }
            SendMessageW(
                self.handle,
                TTM_ADDTOOLW,
                0,
                &self.info() as *const _ as isize,
            );
        }
        let dpi = GetDpiForWindow(owner).max(96);
        let next = wide(text);
        let changed = self.text != next;
        if changed {
            self.hide();
            self.text = next;
            SendMessageW(
                self.handle,
                TTM_UPDATETIPTEXTW,
                0,
                &self.info() as *const _ as isize,
            );
        }
        if self.dpi != dpi {
            configure(self.handle, dpi);
            self.dpi = dpi;
        }
        if !self.active {
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            let offset = (16. * dpi as f64 / 96.).round() as i32;
            let position =
                ((p.x + offset) as u16 as u32 | (((p.y + offset) as u16 as u32) << 16)) as isize;
            SendMessageW(self.handle, TTM_TRACKPOSITION, 0, position);
            SendMessageW(
                self.handle,
                TTM_TRACKACTIVATE,
                1,
                &self.info() as *const _ as isize,
            );
            self.active = true;
        }
    }
    pub unsafe fn hide(&mut self) {
        if !self.handle.is_null() && IsWindow(self.handle) != 0 {
            SendMessageW(
                self.handle,
                TTM_TRACKACTIVATE,
                0,
                &self.info() as *const _ as isize,
            );
            SendMessageW(self.handle, TTM_POP, 0, 0);
        }
        self.active = false;
    }
    #[cfg(test)]
    pub fn active(&self) -> bool {
        self.active
    }
    #[cfg(test)]
    pub fn text(&self) -> String {
        String::from_utf16_lossy(&self.text[..self.text.len().saturating_sub(1)])
    }
}
impl Drop for Tip {
    fn drop(&mut self) {
        unsafe {
            if !self.handle.is_null() && IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_unicode_title_is_preserved_and_tip_is_stable_then_dismissible() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                null(),
                0,
                0,
                0,
                200,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!owner.is_null());
            let mut tip = Tip::default();
            let title = format!("Application closed — {} & 漢字", "Long title ".repeat(100));
            tip.show(owner, &title);
            assert!(!tip.handle.is_null());
            assert_eq!(tip.text(), title);
            let mut buffer = vec![0u16; title.encode_utf16().count() + 1];
            let mut info = tip.info();
            info.lpszText = buffer.as_mut_ptr();
            SendMessageW(
                tip.handle,
                TTM_GETTEXTW,
                buffer.len(),
                &mut info as *mut _ as isize,
            );
            assert_eq!(
                String::from_utf16_lossy(&buffer[..buffer.iter().position(|c| *c == 0).unwrap()]),
                title
            );
            assert_eq!(
                SendMessageW(tip.handle, TTM_GETDELAYTIME, TTDT_INITIAL as usize, 0),
                0
            );
            let handle = tip.handle;
            tip.show(owner, &title);
            assert_eq!(tip.handle, handle);
            assert!(tip.active);
            tip.hide();
            assert!(!tip.active);
            tip.show(owner, "Renamed window");
            assert_eq!(tip.text(), "Renamed window");
            tip.hide();
            drop(tip);
            DestroyWindow(owner);
        }
    }
}
