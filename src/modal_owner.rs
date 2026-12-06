//! Restore native modal ownership exactly once, including early exits.
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled},
        WindowsAndMessaging::IsWindow,
    },
};
pub struct ModalOwner {
    window: HWND,
    restore: bool,
}
impl ModalOwner {
    pub unsafe fn new(window: HWND) -> Self {
        let restore = IsWindowEnabled(window) != 0;
        EnableWindow(window, 0);
        Self { window, restore }
    }
    pub unsafe fn restore(&mut self) {
        if self.restore && IsWindow(self.window) != 0 {
            EnableWindow(self.window, 1);
        }
        self.restore = false;
    }
}
impl Drop for ModalOwner {
    fn drop(&mut self) {
        unsafe {
            self.restore();
        }
    }
}
