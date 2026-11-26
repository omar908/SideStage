//! Native window-event source. Callbacks record geometry and post typed enrollment events; policy lives in tracking.
use crate::geometry::{History, Observation};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    sync::atomic::{AtomicIsize, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};
pub const MESSAGE: u32 = WM_APP + 3;
pub const FOREGROUND_MESSAGE: u32 = WM_APP + 27;
static DESTINATION: AtomicIsize = AtomicIsize::new(0);
thread_local! {static HISTORY:RefCell<Weak<RefCell<History>>>=const {RefCell::new(Weak::new())};}
pub struct Source {
    hooks: Vec<HWINEVENTHOOK>,
    history: Rc<RefCell<History>>,
}
impl Source {
    pub fn new(destination: HWND) -> Result<Self, String> {
        let history = Rc::new(RefCell::new(History::default()));
        for c in crate::platform::windows() {
            unsafe {
                history
                    .borrow_mut()
                    .observe(crate::platform::hwnd(c.handle));
            }
        }
        HISTORY.with(|h| *h.borrow_mut() = Rc::downgrade(&history));
        DESTINATION.store(destination as isize, Ordering::Relaxed);
        let mut watch = Self {
            hooks: Vec::new(),
            history,
        };
        for (first, last) in [
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZESTART),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY),
        ] {
            let hook = unsafe {
                SetWinEventHook(
                    first,
                    last,
                    std::ptr::null_mut(),
                    Some(event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if hook.is_null() {
                return Err(crate::platform::err(
                    "Source window geometry/minimize events",
                ));
            }
            watch.hooks.push(hook);
        }
        Ok(watch)
    }
    pub fn geometry(&self, source: HWND) -> Option<Observation> {
        self.history.try_borrow().ok().and_then(|h| h.get(source))
    }
}
unsafe extern "system" fn event(
    _: HWINEVENTHOOK,
    kind: u32,
    source: HWND,
    object: i32,
    child: i32,
    _: u32,
    time: u32,
) {
    if source.is_null() {
        return;
    }
    HISTORY.with(|slot| {
        let history = slot.borrow().upgrade();
        if let Some(history) = history {
            if let Ok(mut h) = history.try_borrow_mut() {
                if matches!(kind, EVENT_OBJECT_CREATE | EVENT_OBJECT_DESTROY)
                    && object == OBJID_WINDOW
                    && child == 0
                {
                    h.forget(source);
                } else if matches!(
                    kind,
                    EVENT_SYSTEM_FOREGROUND | EVENT_SYSTEM_MOVESIZEEND | EVENT_SYSTEM_MINIMIZESTART
                ) || (kind == EVENT_OBJECT_LOCATIONCHANGE
                    && object == OBJID_WINDOW
                    && child == 0)
                {
                    h.observe(source);
                }
            }
        }
    });
    if matches!(kind, EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_FOREGROUND) {
        let destination = DESTINATION.load(Ordering::Relaxed) as HWND;
        if !destination.is_null() {
            let message = if kind == EVENT_SYSTEM_FOREGROUND {
                FOREGROUND_MESSAGE
            } else {
                MESSAGE
            };
            PostMessageW(destination, message, source as usize, time as isize);
        }
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        DESTINATION.store(0, Ordering::Relaxed);
        HISTORY.with(|h| *h.borrow_mut() = Weak::new());
        for hook in self.hooks.drain(..) {
            unsafe {
                UnhookWinEvent(hook);
            }
        }
    }
}

/// Keep native message decoding out of the application coordinator.
pub fn decode(message: u32, w: usize, l: isize) -> Option<crate::tracking::Event> {
    match message {
        MESSAGE => Some(crate::tracking::Event::MinimizeStarted {
            window: w as u64,
            at: l as u32,
        }),
        FOREGROUND_MESSAGE => Some(crate::tracking::Event::ForegroundChanged {
            window: w as u64,
            at: l as u32,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoding_retains_window_and_wrapped_native_timestamp() {
        assert_eq!(
            decode(FOREGROUND_MESSAGE, 42, -1),
            Some(crate::tracking::Event::ForegroundChanged {
                window: 42,
                at: u32::MAX
            })
        );
        assert_eq!(decode(0, 42, -1), None);
        assert_eq!(
            decode(MESSAGE, 42, -1),
            Some(crate::tracking::Event::MinimizeStarted {
                window: 42,
                at: u32::MAX
            })
        );
    }
}
