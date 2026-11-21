//! Out-of-context notification hook: no injection and no keyboard/mouse hook.
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};
pub const MESSAGE: u32 = WM_APP + 3;
static DESTINATION: AtomicIsize = AtomicIsize::new(0);
pub struct Watch(HWINEVENTHOOK);
impl Watch {
    pub fn new(destination: HWND) -> Result<Self, String> {
        DESTINATION.store(destination as isize, Ordering::Relaxed);
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_SYSTEM_MINIMIZESTART,
                std::ptr::null_mut(),
                Some(event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_null() {
            DESTINATION.store(0, Ordering::Relaxed);
            return Err(crate::platform::err("Watch minimize events"));
        }
        Ok(Self(hook))
    }
}
unsafe extern "system" fn event(
    _: HWINEVENTHOOK,
    _: u32,
    source: HWND,
    _: i32,
    _: i32,
    _: u32,
    time: u32,
) {
    let destination = DESTINATION.load(Ordering::Relaxed) as HWND;
    if !destination.is_null() && !source.is_null() {
        PostMessageW(destination, MESSAGE, source as usize, time as isize);
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        DESTINATION.store(0, Ordering::Relaxed);
        unsafe {
            UnhookWinEvent(self.0);
        }
    }
}
