//! Shared native modal lifecycle: ownership, input routing, completion wake-up and quit propagation.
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

#[derive(Clone, Copy)]
pub enum Input {
    Dialog,
    Raw,
}
/// Completion can arrive through a sent message while GetMessage waits for a queued one.
/// Wake the pump without inventing another close action or touching source windows.
pub fn wake() {
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
            windows_sys::Win32::System::Threading::GetCurrentThreadId(),
            windows_sys::Win32::UI::WindowsAndMessaging::WM_NULL,
            0,
            0,
        );
    }
}
pub fn complete<T>(done: &mut Option<T>, answer: T) {
    *done = Some(answer);
    wake();
}
/// Clear a dead window's state pointer and let any nested pump notice its destruction.
pub unsafe fn detached(window: HWND) {
    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
        window,
        windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
        0,
    );
    wake();
}
/// Standard EDIT controls do not provide Ctrl+A themselves. Route it before
/// IsDialogMessage, restricted to this dialog's edit controls (never raw overlays).
unsafe fn select_all_edit(
    window: HWND,
    message: &windows_sys::Win32::UI::WindowsAndMessaging::MSG,
    control: bool,
    alt: bool,
) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if message.message != WM_KEYDOWN
        || message.wParam != b'A' as usize
        || !control
        || alt
        || IsChild(window, message.hwnd) == 0
    {
        return false;
    }
    let mut class = [0u16; 32];
    let len = GetClassNameW(message.hwnd, class.as_mut_ptr(), class.len() as i32);
    if len <= 0 || !String::from_utf16_lossy(&class[..len as usize]).eq_ignore_ascii_case("Edit") {
        return false;
    }
    SendMessageW(
        message.hwnd,
        windows_sys::Win32::UI::Controls::EM_SETSEL,
        0,
        -1,
    );
    true
}
pub struct Session {
    window: HWND,
    owner: Option<ModalOwner>,
    focus: Option<HWND>,
    input: Input,
    quit: Option<i32>,
    finished: bool,
}
impl Session {
    pub unsafe fn owned(owner: HWND, window: HWND) -> Self {
        let focus = (IsWindowEnabled(owner) != 0).then_some(owner);
        Self {
            window,
            owner: Some(ModalOwner::new(owner)),
            focus,
            input: Input::Dialog,
            quit: None,
            finished: false,
        }
    }
    /// Capture overlays do not disable or reactivate the hidden color editor.
    pub fn raw(window: HWND) -> Self {
        Self {
            window,
            owner: None,
            focus: None,
            input: Input::Raw,
            quit: None,
            finished: false,
        }
    }
    pub unsafe fn run(&mut self, mut done: impl FnMut() -> bool) -> Result<(), String> {
        use std::ptr::null_mut;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        loop {
            if done() || IsWindow(self.window) == 0 {
                return Ok(());
            }
            let mut message = MSG::default();
            let result = GetMessageW(&mut message, null_mut(), 0, 0);
            if result == 0 {
                self.quit = Some(message.wParam as i32);
                return Ok(());
            }
            if result < 0 {
                return Err(crate::platform::err("Read modal window messages"));
            }
            // GetMessage may dispatch sent messages before returning a queued message.
            // Process WM_QUIT above, but do not route a stale dialog message after completion.
            if done() || IsWindow(self.window) == 0 {
                // Do not consume an unrelated owner/timer message merely because a sent
                // completion message ran inside GetMessage. Only stale dialog input is ignored.
                if message.hwnd != self.window && IsChild(self.window, message.hwnd) == 0 {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
                return Ok(());
            }
            if matches!(self.input, Input::Dialog) {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                    GetKeyState, VK_CONTROL, VK_MENU,
                };
                if select_all_edit(
                    self.window,
                    &message,
                    GetKeyState(VK_CONTROL as i32) < 0,
                    GetKeyState(VK_MENU as i32) < 0,
                ) {
                    continue;
                }
            }
            if matches!(self.input, Input::Raw) || IsDialogMessageW(self.window, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    pub unsafe fn finish(&mut self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        if self.finished {
            return;
        }
        self.finished = true;
        if let Some(owner) = &mut self.owner {
            owner.restore();
        }
        if IsWindow(self.window) != 0 {
            DestroyWindow(self.window);
        }
        if let Some(owner) = self
            .focus
            .filter(|owner| IsWindow(*owner) != 0 && IsWindowVisible(*owner) != 0)
        {
            SetForegroundWindow(owner);
        }
        if let Some(code) = self.quit.take() {
            PostQuitMessage(code);
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            self.finish();
        }
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*,
    };
    const OWNER_EVENT: u32 = WM_APP + 200;
    const DESTROY_DIALOG: u32 = WM_APP + 201;
    #[derive(Default)]
    struct State {
        done: RefCell<Option<bool>>,
        events: Cell<usize>,
        owner_at_destroy: Cell<Option<bool>>,
    }
    unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if msg == WM_NCCREATE {
            SetWindowLongPtrW(
                h,
                GWLP_USERDATA,
                (*(l as *const CREATESTRUCTW)).lpCreateParams as isize,
            );
        }
        let pointer = GetWindowLongPtrW(h, GWLP_USERDATA) as *const State;
        if pointer.is_null() {
            return DefWindowProcW(h, msg, w, l);
        }
        let state = &*pointer;
        match msg {
            WM_CLOSE => {
                complete(&mut *state.done.borrow_mut(), false);
                0
            }
            WM_COMMAND if w & 0xffff == IDOK as usize || w & 0xffff == IDCANCEL as usize => {
                complete(&mut *state.done.borrow_mut(), w & 0xffff == IDOK as usize);
                0
            }
            WM_KEYDOWN if w == 27 => {
                complete(&mut *state.done.borrow_mut(), true);
                0
            }
            OWNER_EVENT => {
                state.events.set(state.events.get() + 1);
                0
            }
            DESTROY_DIALOG => {
                DestroyWindow(h);
                0
            }
            WM_NCDESTROY => {
                let owner = GetWindow(h, GW_OWNER);
                if !owner.is_null() {
                    state
                        .owner_at_destroy
                        .set(Some(IsWindowEnabled(owner) != 0));
                }
                detached(h);
                DefWindowProcW(h, msg, w, l)
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
    unsafe fn window(owner: HWND, state: &State) -> HWND {
        let class = crate::platform::wide("SideStage.ModalSessionTest");
        let module = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        assert!(RegisterClassW(&wc) != 0 || GetLastError() == ERROR_CLASS_ALREADY_EXISTS);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            320,
            240,
            owner,
            null_mut(),
            module,
            state as *const State as _,
        );
        assert!(!h.is_null());
        h
    }
    struct Fixture {
        owner: HWND,
        dialog: HWND,
        owner_state: Box<State>,
        state: Box<State>,
    }
    impl Fixture {
        unsafe fn new() -> Self {
            let owner_state = Box::<State>::default();
            let owner = window(null_mut(), &owner_state);
            let state = Box::<State>::default();
            let dialog = window(owner, &state);
            Self {
                owner,
                dialog,
                owner_state,
                state,
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            unsafe {
                if IsWindow(self.dialog) != 0 {
                    DestroyWindow(self.dialog);
                }
                if IsWindow(self.owner) != 0 {
                    DestroyWindow(self.owner);
                }
            }
        }
    }
    #[test]
    fn control_a_selects_only_dialog_edit_text_and_preserves_other_keys() {
        unsafe {
            let f = Fixture::new();
            let edit = CreateWindowExW(
                0,
                crate::platform::wide("EDIT").as_ptr(),
                crate::platform::wide("Workspace name").as_ptr(),
                WS_CHILD,
                0,
                0,
                120,
                24,
                f.dialog,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!edit.is_null());
            let mut message = MSG {
                hwnd: edit,
                message: WM_KEYDOWN,
                wParam: b'A' as usize,
                ..Default::default()
            };
            SendMessageW(edit, windows_sys::Win32::UI::Controls::EM_SETSEL, 3, 3);
            assert!(!select_all_edit(f.dialog, &message, false, false));
            assert!(!select_all_edit(f.dialog, &message, true, true));
            assert!(!select_all_edit(
                f.owner,
                &MSG {
                    hwnd: f.owner,
                    ..message
                },
                true,
                false
            ));
            message.wParam = b'B' as usize;
            assert!(!select_all_edit(f.dialog, &message, true, false));
            message.wParam = b'A' as usize;
            assert!(select_all_edit(f.dialog, &message, true, false));
            let mut start = 99u32;
            let mut end = 99u32;
            SendMessageW(
                edit,
                windows_sys::Win32::UI::Controls::EM_GETSEL,
                &mut start as *mut _ as usize,
                &mut end as *mut _ as isize,
            );
            assert_eq!((start, end), (0, 14));
        }
    }
    #[test]
    fn close_cancel_save_and_escape_restore_owner_before_destroying_dialog() {
        unsafe {
            for (message, w, answer) in [
                (WM_SYSCOMMAND, SC_CLOSE as usize, false),
                (WM_CLOSE, 0, false),
                (WM_COMMAND, IDCANCEL as usize, false),
                (WM_COMMAND, IDOK as usize, true),
                (WM_KEYDOWN, 27, false),
            ] {
                let f = Fixture::new();
                let mut modal = Session::owned(f.owner, f.dialog);
                assert_eq!(IsWindowEnabled(f.owner), 0);
                assert_eq!(IsWindowVisible(f.dialog), 0);
                PostMessageW(f.dialog, message, w, 0);
                modal.run(|| f.state.done.borrow().is_some()).unwrap();
                assert_eq!(*f.state.done.borrow(), Some(answer));
                modal.finish();
                assert_ne!(IsWindowEnabled(f.owner), 0);
                assert_eq!(f.state.owner_at_destroy.get(), Some(true));
                assert_eq!(IsWindow(f.dialog), 0);
                modal.finish();
                assert_ne!(IsWindow(f.owner), 0);
            }
        }
    }
    #[test]
    fn early_return_and_unwind_restore_owner_and_destroy_the_private_dialog() {
        unsafe {
            let f = Fixture::new();
            fn early(f: &Fixture) -> Result<(), ()> {
                let _session = unsafe { Session::owned(f.owner, f.dialog) };
                Err(())
            }
            assert!(early(&f).is_err());
            assert_ne!(IsWindowEnabled(f.owner), 0);
            assert_eq!(IsWindow(f.dialog), 0);
            let f = Fixture::new();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _session = Session::owned(f.owner, f.dialog);
                panic!("private modal test");
            }));
            assert!(result.is_err());
            assert_ne!(IsWindowEnabled(f.owner), 0);
            assert_eq!(IsWindow(f.dialog), 0);
        }
    }
    #[test]
    fn nested_dialog_restores_only_its_owner_and_preserves_disabled_parent() {
        unsafe {
            let f = Fixture::new();
            let mut outer = Session::owned(f.owner, f.dialog);
            let inner_state = Box::<State>::default();
            let inner = window(f.dialog, &inner_state);
            let mut modal = Session::owned(f.dialog, inner);
            assert_eq!(IsWindowEnabled(f.owner), 0);
            assert_eq!(IsWindowEnabled(f.dialog), 0);
            PostMessageW(inner, WM_CLOSE, 0, 0);
            modal.run(|| inner_state.done.borrow().is_some()).unwrap();
            modal.finish();
            assert_ne!(IsWindowEnabled(f.dialog), 0);
            assert_eq!(IsWindowEnabled(f.owner), 0);
            outer.finish();
            assert_ne!(IsWindowEnabled(f.owner), 0);
            let f = Fixture::new();
            EnableWindow(f.owner, 0);
            {
                let _modal = Session::owned(f.owner, f.dialog);
            }
            assert_eq!(IsWindowEnabled(f.owner), 0);
        }
    }
    #[test]
    fn quit_code_is_reposted_once_after_cleanup() {
        unsafe {
            let f = Fixture::new();
            let mut modal = Session::owned(f.owner, f.dialog);
            PostQuitMessage(37);
            modal.run(|| false).unwrap();
            assert_eq!(modal.quit, Some(37), "quit must be consumed before cleanup");
            assert_eq!(IsWindowEnabled(f.owner), 0);
            modal.finish();
            assert_ne!(IsWindowEnabled(f.owner), 0);
            let mut message = MSG::default();
            // WM_QUIT is synthesized after posted messages (including destruction wake-ups).
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            assert_eq!(message.message, WM_QUIT);
            assert_eq!(message.wParam, 37);
            modal.finish();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                assert_ne!(message.message, WM_QUIT, "cleanup reposted quit twice");
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    #[test]
    fn external_destroy_ends_pump_and_raw_mode_does_not_disable_owner_or_route_dialog_keys() {
        unsafe {
            let f = Fixture::new();
            let mut modal = Session::owned(f.owner, f.dialog);
            PostMessageW(f.dialog, DESTROY_DIALOG, 0, 0);
            modal.run(|| false).unwrap();
            modal.finish();
            assert_ne!(IsWindowEnabled(f.owner), 0);
            let f = Fixture::new();
            let mut modal = Session::raw(f.dialog);
            assert_ne!(IsWindowEnabled(f.owner), 0);
            PostMessageW(f.dialog, WM_KEYDOWN, 27, 0);
            modal.run(|| f.state.done.borrow().is_some()).unwrap();
            assert_eq!(*f.state.done.borrow(), Some(true));
            modal.finish();
            assert_ne!(IsWindowEnabled(f.owner), 0);
        }
    }
    #[test]
    fn owner_messages_are_dispatched_when_sent_completion_happens_during_get_message() {
        unsafe {
            let f = Fixture::new();
            let mut modal = Session::owned(f.owner, f.dialog);
            let mut pending = MSG::default();
            while PeekMessageW(&mut pending, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&pending);
                DispatchMessageW(&pending);
            }
            PostMessageW(f.owner, OWNER_EVENT, 0, 0);
            let mut calls = 0;
            modal
                .run(|| {
                    calls += 1;
                    calls >= 2
                })
                .unwrap();
            assert_eq!(f.owner_state.events.get(), 1);
            modal.finish();
        }
    }
}
