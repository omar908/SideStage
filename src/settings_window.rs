mod controls;
mod layout;
// Single modeless native Settings window. Requests are posted; application actions never run under a UI borrow.
use crate::{
    platform::{self, wide},
    settings_model::{self as model, Change, Feedback, Key, Values, CATEGORIES, KEYS},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, SystemServices::SS_NOPREFIX},
    UI::{
        Controls::*,
        HiDpi::*,
        Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
pub const MESSAGE: u32 = WM_APP + 28;
const FOCUS_ROW: u32 = WM_APP + 29;
const LAYOUT_READY: u32 = WM_APP + 30;
const CATEGORY: usize = 10;
const NARROW_CATEGORY: usize = 11;
const PANE: usize = 12;
const INTRO: usize = 13;
const FOOTER: usize = 14;
const SAVE_RETRY: usize = 15;
const INPUT: usize = 100;
const LABEL: usize = 200;
const DEFAULT: usize = 300;
const RESET: usize = 400;
const STATUS: usize = 500;
const RETRY: usize = 600;
const DIAGNOSTICS: usize = 700;
const REPAIR: usize = 701;
const UPDATES: usize = 702;
const EXCLUDED: usize = 703;
pub enum Request {
    Change(Change),
    Command(usize),
    SaveAgain,
}
struct State {
    owner: HWND,
    pane: HWND,
    visuals: crate::appearance::Style,
    font: HFONT,
    dpi: u32,
    category: usize,
    offset: i32,
    values: Values,
    monitors: Vec<String>,
    save_error: Option<String>,
    pending: model::Pending,
    commands: Vec<Request>,
    feedback: BTreeMap<Key, Feedback>,
    last: BTreeMap<Key, Change>,
    dirty: BTreeSet<Key>,
    syncing: bool,
}
pub struct Window {
    pub handle: HWND,
    state: Box<RefCell<State>>,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let instance = GetModuleHandleW(null());
        for (name, proc) in [
            (
                "StageManagerPrototype.Settings",
                Some(procedure as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
            ),
            (
                "StageManagerPrototype.SettingsContent",
                Some(
                    content_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
                ),
            ),
        ] {
            let class = wide(name);
            let wc = WNDCLASSW {
                lpfnWndProc: proc,
                hInstance: instance,
                hIcon: platform::app_icon(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: GetSysColorBrush(COLOR_WINDOW),
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(platform::err("Register Settings"));
            }
        }
        let state = Box::new(RefCell::new(State {
            owner,
            pane: null_mut(),
            visuals: crate::appearance::Style::new(false),
            font: null_mut(),
            dpi: 0,
            category: 0,
            offset: 0,
            values: Values::default(),
            monitors: vec![],
            save_error: None,
            pending: Default::default(),
            commands: vec![],
            feedback: BTreeMap::new(),
            last: BTreeMap::new(),
            dirty: BTreeSet::new(),
            syncing: false,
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
        let w = ((780. * scale).round() as i32)
            .min(info.rcWork.right - info.rcWork.left - 24)
            .max(200);
        let height = ((680. * scale).round() as i32)
            .min(info.rcWork.bottom - info.rcWork.top - 24)
            .max(200);
        let handle = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_CONTROLPARENT,
            wide("StageManagerPrototype.Settings").as_ptr(),
            wide("SideStage — Settings").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            info.rcWork.left + 12,
            info.rcWork.top + 12,
            w,
            height,
            owner,
            null_mut(),
            instance,
            &*state as *const RefCell<State> as _,
        );
        if handle.is_null() {
            return Err(platform::err("Create Settings"));
        }
        let window = Self { handle, state };
        {
            let mut s = window.state.borrow_mut();
            s.create(handle)?;
            s.visuals.attach(handle);
            s.sync_controls(handle);
            s.layout(handle);
        }
        Ok(window)
    }
    pub unsafe fn show(&self) {
        if IsWindowVisible(self.handle) == 0 {
            self.begin_session();
        }
        ShowWindow(
            self.handle,
            if IsIconic(self.handle) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        SetForegroundWindow(self.handle);
        SetFocus(GetDlgItem(
            self.handle,
            if self.state.borrow().wide(self.handle) {
                CATEGORY
            } else {
                NARROW_CATEGORY
            } as i32,
        ));
    }
    unsafe fn begin_session(&self) {
        if let Ok(mut s) = self.state.try_borrow_mut() {
            s.feedback.retain(|_, f| !matches!(f, Feedback::Saved));
            s.sync_controls(self.handle);
            s.layout(self.handle);
        }
    }
    pub unsafe fn update(&self, values: Values, monitors: Vec<String>, save_error: Option<String>) {
        if let Ok(mut s) = self.state.try_borrow_mut() {
            if s.values != values || s.monitors != monitors || s.save_error != save_error {
                s.values = values;
                s.monitors = monitors;
                s.save_error = save_error;
                s.sync_controls(self.handle);
                s.layout(self.handle);
            }
        }
    }
    pub unsafe fn finish(&self, change: Change, result: Result<(), model::Failure>) {
        let key = change.key();
        if let Ok(mut s) = self.state.try_borrow_mut() {
            s.last.insert(key, change);
            s.feedback.insert(
                key,
                match result {
                    Ok(()) => Feedback::Saved,
                    Err(e) if e.persistence => Feedback::SaveError(e.message),
                    Err(e) => Feedback::Error(e.message),
                },
            );
            s.sync_controls(self.handle);
            s.layout(self.handle);
        }
    }
    pub fn saved_again(&self, result: Result<(), String>) {
        if result.is_ok() {
            let mut s = self.state.borrow_mut();
            let keys = s.last.keys().copied().collect::<Vec<_>>();
            for key in keys {
                if !s.dirty.contains(&key)
                    && matches!(s.feedback.get(&key), Some(Feedback::SaveError(_)))
                {
                    s.feedback.insert(key, Feedback::Saved);
                }
            }
            unsafe {
                s.sync_controls(self.handle);
                s.layout(self.handle);
            }
        }
    }
    pub unsafe fn action_feedback(&self, text: &str) {
        if self.state.borrow().save_error.is_none() {
            SetWindowTextW(GetDlgItem(self.handle, FOOTER as i32), wide(text).as_ptr());
        }
    }
    pub fn take(&self) -> Vec<Request> {
        let mut s = self.state.borrow_mut();
        let mut requests = std::mem::take(&mut s.commands);
        requests.extend(s.pending.take().into_iter().map(Request::Change));
        requests
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
            let font = self.state.borrow().font;
            if !font.is_null() {
                DeleteObject(font);
            }
        }
    }
}
impl State {
    fn px(&self, n: i32) -> i32 {
        (n as f64 * self.dpi.max(96) as f64 / 96.).round() as i32
    }
    unsafe fn wide(&self, h: HWND) -> bool {
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        r.right >= self.px(700)
    }
    unsafe fn child(
        &self,
        parent: HWND,
        id: usize,
        class: &str,
        text: &str,
        style: u32,
    ) -> Result<HWND, String> {
        let h = CreateWindowExW(
            if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 },
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            WS_CHILD | WS_CLIPSIBLINGS | style,
            0,
            0,
            1,
            1,
            parent,
            id as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            Err(platform::err("Create Settings control"))
        } else {
            Ok(h)
        }
    }

    unsafe fn queue(&mut self, h: HWND, c: Change) {
        let key = c.key();
        self.last.insert(key, c.clone());
        self.pending.push(c);
        self.dirty.remove(&key);
        self.feedback.remove(&key);
        SetWindowTextW(
            GetDlgItem(self.pane, (STATUS + key as usize) as i32),
            wide("Saving…").as_ptr(),
        );
        PostMessageW(self.owner, MESSAGE, 0, 0);
        let _ = h;
    }
    unsafe fn submit(&mut self, h: HWND, key: Key) {
        if !self.dirty.contains(&key) {
            return;
        }
        let text = platform::title(GetDlgItem(self.pane, (INPUT + key as usize) as i32));
        match key.parse(&text) {
            Ok(c) => self.queue(h, c),
            Err(error) => {
                self.feedback.insert(key, Feedback::Error(error));
                self.sync_controls(h);
                self.layout(h);
            }
        }
    }
    unsafe fn commit_focus(&mut self, h: HWND) {
        let focus = GetFocus();
        for key in KEYS {
            if key.numeric() && focus == GetDlgItem(self.pane, (INPUT + key as usize) as i32) {
                self.submit(h, key);
            }
        }
    }

    unsafe fn command(&mut self, h: HWND, id: usize, n: u32) {
        if self.syncing {
            return;
        }
        if n == CBN_CLOSEUP {
            PostMessageW(h, LAYOUT_READY, 0, 0);
        }
        if (id == CATEGORY && n == LBN_SELCHANGE) || (id == NARROW_CATEGORY && n == CBN_SELCHANGE) {
            self.commit_focus(h);
            let next = SendMessageW(
                GetDlgItem(h, id as i32),
                if id == CATEGORY {
                    LB_GETCURSEL
                } else {
                    CB_GETCURSEL
                },
                0,
                0,
            );
            if next >= 0 && next < CATEGORIES.len() as isize {
                self.category = next as usize;
                self.offset = 0;
                self.sync_controls(h);
                self.layout(h);
            }
            return;
        }
        if (id == DIAGNOSTICS || id == REPAIR || id == UPDATES || id == EXCLUDED) && n == BN_CLICKED
        {
            self.commands.push(Request::Command(if id == DIAGNOSTICS {
                crate::controls::DIAGNOSTICS
            } else if id == EXCLUDED {
                crate::controls::EXCLUDED_APPS
            } else if id == UPDATES {
                crate::controls::UPDATES
            } else {
                crate::controls::REPAIR_DOCK
            }));
            PostMessageW(self.owner, MESSAGE, 0, 0);
            return;
        }
        if id == SAVE_RETRY && n == BN_CLICKED {
            self.commands.push(Request::SaveAgain);
            PostMessageW(self.owner, MESSAGE, 0, 0);
            return;
        }
        for key in KEYS {
            let i = key as usize;
            if id == RESET + i && n == BN_CLICKED {
                self.dirty.remove(&key);
                let default =
                    key.default_change(self.monitors.first().map(|s| s.as_str()).unwrap_or(""));
                self.queue(h, default);
                return;
            }
            if id == RETRY + i && n == BN_CLICKED {
                if self.dirty.contains(&key) {
                    self.submit(h, key);
                    return;
                }
                if let Some(c) = self.last.get(&key).cloned() {
                    self.queue(h, c);
                } else {
                    self.submit(h, key);
                }
                return;
            }
            if id != INPUT + i {
                continue;
            }
            if key == Key::Background && n == BN_CLICKED {
                self.commands
                    .push(Request::Command(crate::controls::BACKGROUND_COLOR));
                PostMessageW(self.owner, MESSAGE, 0, 0);
                return;
            }
            if key.toggle() && n == BN_CLICKED {
                let checked =
                    SendMessageW(GetDlgItem(self.pane, id as i32), BM_GETCHECK, 0, 0) != 0;
                if let Ok(c) = key.parse(&checked.to_string()) {
                    self.queue(h, c);
                }
                return;
            }
            if key.numeric() {
                if n == EN_CHANGE {
                    self.dirty.insert(key);
                } else if n == EN_KILLFOCUS {
                    self.submit(h, key);
                } else if n == EN_SETFOCUS {
                    // Focus scrolling is deferred uniformly through focus_control_proc.
                }

                return;
            }
            if n == CBN_SELCHANGE {
                let input = GetDlgItem(self.pane, id as i32);
                let selection = SendMessageW(input, CB_GETCURSEL, 0, 0);
                if selection >= 0 {
                    let len =
                        SendMessageW(input, CB_GETLBTEXTLEN, selection as usize, 0).max(0) as usize;
                    let mut text = vec![0u16; len + 1];
                    SendMessageW(
                        input,
                        CB_GETLBTEXT,
                        selection as usize,
                        text.as_mut_ptr() as isize,
                    );
                    let value = String::from_utf16_lossy(&text[..len]);
                    if value != key.text(&self.values) {
                        if let Ok(c) = key.parse(&value) {
                            self.queue(h, c);
                        }
                    }
                }
                return;
            }
        }
    }
}
unsafe extern "system" fn focus_control_proc(
    child: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    key: usize,
    owner: usize,
) -> LRESULT {
    if msg == WM_MOUSEWHEEL {
        let combo = GetDlgCtrlID(child) == NARROW_CATEGORY as i32
            || KEYS
                .get(key)
                .is_some_and(|k| !k.choices().is_empty() || *k == Key::Monitor);
        if combo && SendMessageW(child, CB_GETDROPPEDSTATE, 0, 0) == 0 {
            let pane = GetDlgItem(owner as HWND, PANE as i32);
            if !pane.is_null() {
                PostMessageW(pane, WM_MOUSEWHEEL, w, l);
            }
            return 0;
        }
    }
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(child, Some(focus_control_proc), key);
    }
    if msg == WM_SETFOCUS
        && (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(1) as u16 & 0x8000) == 0
    {
        PostMessageW(owner as HWND, FOCUS_ROW, key, child as isize);
    }
    DefSubclassProc(child, msg, w, l)
}
unsafe extern "system" fn content_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let parent = GetParent(h);
    if let Some(result) = crate::appearance::paint_solid(h, parent, msg, w) {
        return result;
    }
    if matches!(
        msg,
        WM_COMMAND | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_DRAWITEM
    ) {
        return SendMessageW(parent, msg, w, l);
    }
    let ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const RefCell<State>;
    if !ptr.is_null() && (msg == WM_MOUSEWHEEL || msg == WM_VSCROLL) {
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            if msg == WM_MOUSEWHEEL {
                let px = s.px(60);
                s.scroll(parent, -(((w >> 16) as u16) as i16 as i32) / 120 * px);
            } else {
                let mut info = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_ALL,
                    ..Default::default()
                };
                GetScrollInfo(h, SB_VERT, &mut info);
                s.offset = match (w & 0xffff) as i32 {
                    SB_LINEUP => s.offset - s.px(36),
                    SB_LINEDOWN => s.offset + s.px(36),
                    SB_PAGEUP => s.offset - info.nPage as i32,
                    SB_PAGEDOWN => s.offset + info.nPage as i32,
                    SB_THUMBTRACK | SB_THUMBPOSITION => info.nTrackPos,
                    _ => s.offset,
                };
                s.layout(parent);
            }
        }
        return 0;
    }
    DefWindowProcW(h, msg, w, l)
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(result) = crate::appearance::paint_solid(h, h, msg, w) {
        return result;
    }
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
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return DefWindowProcW(h, msg, w, l);
    }
    if msg == WM_GETMINMAXINFO {
        let scale = GetDpiForWindow(h).max(96) as f64 / 96.;
        let limits = &mut *(l as *mut MINMAXINFO);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
        limits.ptMinTrackSize.x = ((420. * scale) as i32).min(info.rcWork.right - info.rcWork.left);
        limits.ptMinTrackSize.y = ((300. * scale) as i32).min(info.rcWork.bottom - info.rcWork.top);
        return 0;
    }
    let Ok(mut s) = (*ptr).try_borrow_mut() else {
        return DefWindowProcW(h, msg, w, l);
    };
    match msg {
        LAYOUT_READY => {
            if !s.dropdown_open(h) {
                s.sync_controls(h);
            }
            s.layout(h);
            return 0;
        }
        FOCUS_ROW => {
            if GetFocus() == l as HWND {
                if let Some(key) = KEYS.get(w) {
                    s.ensure_row(h, *key);
                } else {
                    s.ensure_advanced(h, w.saturating_sub(KEYS.len()));
                }
            }
            return 0;
        }
        WM_CLOSE => {
            s.commit_focus(h);
            ShowWindow(h, SW_HIDE);
            return 0;
        }
        WM_COMMAND => {
            let id = w & 0xffff;
            if id == IDCANCEL as usize {
                s.commit_focus(h);
                ShowWindow(h, SW_HIDE);
            } else if id == IDOK as usize {
                s.commit_focus(h);
            } else {
                s.command(h, id, (w >> 16) as u32);
            }
            return 0;
        }
        WM_SIZE => {
            s.layout(h);
            return 0;
        }
        WM_DPICHANGED => {
            let r = *(l as *const RECT);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            s.layout(h);
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            SetBkMode(w as HDC, TRANSPARENT as i32);
            SetTextColor(w as HDC, s.visuals.text());
            return s.visuals.panel() as isize;
        }
        _ => {}
    }
    drop(s);
    DefWindowProcW(h, msg, w, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    unsafe fn changed(window: &Window, key: Key, text: &str) {
        let pane = window.state.borrow().pane;
        SetWindowTextW(
            GetDlgItem(pane, (INPUT + key as usize) as i32),
            wide(text).as_ptr(),
        );
        SendMessageW(
            window.handle,
            WM_COMMAND,
            (INPUT + key as usize) | ((EN_KILLFOCUS as usize) << 16),
            GetDlgItem(pane, (INPUT + key as usize) as i32) as isize,
        );
    }
    #[test]
    fn paint_erases_content_even_when_settings_state_is_busy() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let pane = window.state.borrow().pane;
            let dc = CreateCompatibleDC(null_mut());
            let bitmap = CreateBitmap(8, 8, 1, 32, null());
            assert!(!bitmap.is_null());
            let old = SelectObject(dc, bitmap);
            let mut brush = LOGBRUSH::default();
            GetObjectW(
                crate::appearance::background_brush(window.handle),
                std::mem::size_of::<LOGBRUSH>() as i32,
                &mut brush as *mut _ as _,
            );
            let _busy = window.state.borrow_mut();
            SetPixel(dc, 0, 0, 0xff00ff);
            assert_eq!(SendMessageW(pane, WM_ERASEBKGND, dc as usize, 0), 1);
            assert_eq!(GetPixel(dc, 0, 0), brush.lbColor);
            SetPixel(dc, 0, 0, 0xff00ff);
            assert_eq!(
                SendMessageW(window.handle, WM_ERASEBKGND, dc as usize, 0),
                1
            );
            assert_eq!(GetPixel(dc, 0, 0), brush.lbColor);
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
        }
    }
    #[test]
    fn wheel_over_closed_choices_scrolls_content_without_changing_preferences() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            w.update(
                Values {
                    monitor: "DISPLAY1".into(),
                    ..Default::default()
                },
                vec!["DISPLAY1".into(), "DISPLAY2".into()],
                None,
            );
            MoveWindow(w.handle, 0, 0, 460, 320, 0);
            let pane = w.state.borrow().pane;
            let wheel = (-120i16 as u16 as usize) << 16;
            for key in [
                Key::Layout,
                Key::Side,
                Key::Order,
                Key::Backend,
                Key::Monitor,
            ] {
                {
                    let mut s = w.state.borrow_mut();
                    s.category = key.category();
                    s.offset = 0;
                    s.sync_controls(w.handle);
                    s.layout(w.handle);
                }
                let input = GetDlgItem(pane, (INPUT + key as usize) as i32);
                let selected = SendMessageW(input, CB_GETCURSEL, 0, 0);
                SendMessageW(input, WM_MOUSEWHEEL, wheel, 0);
                let mut msg = std::mem::zeroed();
                while PeekMessageW(&mut msg, pane, WM_MOUSEWHEEL, WM_MOUSEWHEEL, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                assert_eq!(SendMessageW(input, CB_GETCURSEL, 0, 0), selected);
                assert!(w.take().is_empty());
            }
            {
                let mut s = w.state.borrow_mut();
                s.category = 0;
                s.offset = 0;
                s.sync_controls(w.handle);
                s.layout(w.handle);
            }
            let category = GetDlgItem(w.handle, NARROW_CATEGORY as i32);
            SendMessageW(category, WM_MOUSEWHEEL, wheel, 0);
            let mut msg = std::mem::zeroed();
            while PeekMessageW(&mut msg, pane, WM_MOUSEWHEEL, WM_MOUSEWHEEL, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            assert_eq!(SendMessageW(category, CB_GETCURSEL, 0, 0), 0);
            assert_eq!(w.state.borrow().category, 0);
            assert!(w.state.borrow().offset > 0);
            assert!(w.take().is_empty());
        }
    }
    #[test]
    fn theme_refresh_keeps_auto_hide_as_an_operable_checkbox() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            SendMessageW(w.handle, WM_THEMECHANGED, 0, 0);
            let pane = w.state.borrow().pane;
            let input = GetDlgItem(pane, (INPUT + Key::AutoHide as usize) as i32);
            assert_eq!(
                GetWindowLongPtrW(input, GWL_STYLE) as u32 & BS_TYPEMASK as u32,
                BS_AUTOCHECKBOX as u32
            );
            SendMessageW(input, BM_CLICK, 0, 0);
            assert!(matches!(
                w.take().as_slice(),
                [Request::Change(Change::AutoHide(true))]
            ));
        }
    }
    #[test]
    fn auto_hide_checkbox_click_submits_the_enabled_value() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            let pane = w.state.borrow().pane;
            let input = GetDlgItem(pane, (INPUT + Key::AutoHide as usize) as i32);
            SendMessageW(input, BM_CLICK, 0, 0);
            assert!(matches!(
                w.take().as_slice(),
                [Request::Change(Change::AutoHide(true))]
            ));
        }
    }
    #[test]
    fn unchanged_monitor_selection_and_button_focus_never_run_diagnostics() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            w.update(
                Values {
                    monitor: "DISPLAY1".into(),
                    ..Default::default()
                },
                vec!["DISPLAY1".into()],
                None,
            );
            let pane = w.state.borrow().pane;
            SendMessageW(
                w.handle,
                WM_COMMAND,
                (INPUT + Key::Monitor as usize) | ((CBN_SELCHANGE as usize) << 16),
                GetDlgItem(pane, (INPUT + Key::Monitor as usize) as i32) as isize,
            );
            SendMessageW(
                w.handle,
                WM_COMMAND,
                DIAGNOSTICS | ((BN_SETFOCUS as usize) << 16),
                0,
            );
            SendMessageW(
                w.handle,
                WM_COMMAND,
                DIAGNOSTICS | ((CBN_CLOSEUP as usize) << 16),
                0,
            );
            assert!(w.take().is_empty());
            SendMessageW(w.handle, WM_COMMAND, DIAGNOSTICS, 0);
            assert!(matches!(
                w.take().as_slice(),
                [Request::Command(crate::controls::DIAGNOSTICS)]
            ));
            SendMessageW(
                w.handle,
                WM_COMMAND,
                EXCLUDED | ((BN_SETFOCUS as usize) << 16),
                0,
            );
            assert!(w.take().is_empty());
            SendMessageW(w.handle, WM_COMMAND, EXCLUDED, 0);
            assert!(matches!(
                w.take().as_slice(),
                [Request::Command(crate::controls::EXCLUDED_APPS)]
            ));
        }
    }
    #[test]
    fn a_new_settings_session_clears_success_but_keeps_unresolved_errors() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            w.finish(Change::HoverSize(135), Ok(()));
            w.finish(
                Change::FlyoutSize(140),
                Err(model::Failure::save("Disk unavailable".into())),
            );
            w.begin_session();
            let s = w.state.borrow();
            assert!(!s.feedback.contains_key(&Key::HoverSize));
            assert!(matches!(
                s.feedback.get(&Key::FlyoutSize),
                Some(Feedback::SaveError(_))
            ));
        }
    }
    #[test]
    fn scrolling_repositions_rows_without_changing_sizes_or_visibility() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            MoveWindow(w.handle, 0, 0, 460, 320, 0);
            let pane = w.state.borrow().pane;
            let label = GetDlgItem(pane, LABEL as i32);
            let mut before = RECT::default();
            GetWindowRect(label, &mut before);
            let offset;
            {
                let mut s = w.state.borrow_mut();
                let amount = s.px(60);
                s.scroll(w.handle, amount);
                offset = s.offset;
            }
            let mut after = RECT::default();
            GetWindowRect(label, &mut after);
            assert_eq!(before.top - after.top, offset);
            assert_eq!(before.right - before.left, after.right - after.left);
            assert_ne!(
                GetWindowLongPtrW(label, GWL_STYLE) as u32 & WS_CLIPSIBLINGS,
                0
            );
        }
    }
    #[test]
    fn numeric_changes_validate_save_on_blur_and_reset_independently() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            w.update(Values::default(), vec!["DISPLAY1".into()], None);
            assert!(w.take().is_empty());
            changed(&w, Key::HoverSize, "135");
            assert!(matches!(
                w.take().as_slice(),
                [Request::Change(Change::HoverSize(135))]
            ));
            changed(&w, Key::FlyoutSize, "999");
            assert!(w.take().is_empty());
            assert!(matches!(
                w.state.borrow().feedback.get(&Key::FlyoutSize),
                Some(Feedback::Error(_))
            ));
            SendMessageW(w.handle, WM_COMMAND, RESET + Key::FlyoutSize as usize, 0);
            assert!(matches!(
                w.take().as_slice(),
                [Request::Change(Change::FlyoutSize(100))]
            ));
        }
    }
    #[test]
    fn dirty_input_survives_external_updates_and_retry_keeps_absolute_value() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            let pane = w.state.borrow().pane;
            let input = GetDlgItem(pane, (INPUT + Key::HoverSize as usize) as i32);
            SetWindowTextW(input, wide("140").as_ptr());
            w.update(
                Values {
                    sizes: crate::preview_size::Settings {
                        hover_percent: 150,
                        flyout_percent: 75,
                    },
                    ..Default::default()
                },
                vec![],
                None,
            );
            assert_eq!(platform::title(input), "140");
            changed(&w, Key::HoverSize, "140");
            w.take();
            w.finish(
                Change::HoverSize(140),
                Err(model::Failure::save("Disk unavailable".into())),
            );
            SendMessageW(w.handle, WM_COMMAND, RETRY + Key::HoverSize as usize, 0);
            assert!(matches!(
                w.take().as_slice(),
                [Request::Change(Change::HoverSize(140))]
            ));
        }
    }
    #[test]
    fn keyboard_focus_scrolls_every_setting_row_into_the_content_viewport() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            MoveWindow(w.handle, 0, 0, 460, 320, 0);
            let mut s = w.state.borrow_mut();
            s.ensure_row(w.handle, Key::AutoHide);
            assert!(s.offset > 0);
            let row_y = s.px(2 * 140) - s.offset;
            let mut client = RECT::default();
            GetClientRect(s.pane, &mut client);
            assert!(row_y >= 0 && row_y + s.px(132) <= client.bottom);
            s.ensure_row(w.handle, Key::Layout);
            assert_eq!(s.offset, 0);
            s.category = 4;
            s.offset = 0;
            s.layout(w.handle);
            s.ensure_advanced(w.handle, 1);
            for (index, id) in [DIAGNOSTICS, REPAIR, UPDATES, EXCLUDED].iter().enumerate() {
                s.ensure_advanced(w.handle, index);
                let mut row = RECT::default();
                GetWindowRect(GetDlgItem(s.pane, *id as i32), &mut row);
                MapWindowPoints(null_mut(), s.pane, &mut row as *mut RECT as *mut POINT, 2);
                GetClientRect(s.pane, &mut client);
                assert!(
                    row.top >= 0 && row.bottom <= client.bottom,
                    "Advanced action {id} is clipped"
                );
            }
        }
    }
    #[test]
    fn retrying_a_save_does_not_clear_an_unapplied_setting_error() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            w.finish(
                Change::AutoHide(true),
                Err(model::Failure::apply("Docking stopped".into())),
            );
            w.finish(
                Change::HoverSize(140),
                Err(model::Failure::save("Disk unavailable".into())),
            );
            w.saved_again(Ok(()));
            let s = w.state.borrow();
            assert!(matches!(
                s.feedback.get(&Key::AutoHide),
                Some(Feedback::Error(_))
            ));
            assert!(matches!(
                s.feedback.get(&Key::HoverSize),
                Some(Feedback::Saved)
            ));
        }
    }
    #[test]
    fn small_window_scrolls_and_close_keeps_settings_instance() {
        unsafe {
            let w = Window::new(null_mut()).unwrap();
            MoveWindow(w.handle, 0, 0, 460, 320, 0);
            let pane = w.state.borrow().pane;
            let mut info = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_ALL,
                ..Default::default()
            };
            assert_ne!(GetScrollInfo(pane, SB_VERT, &mut info), 0);
            assert!(info.nMax > info.nPage as i32);
            assert_ne!(
                GetWindowLongPtrW(pane, GWL_EXSTYLE) as u32 & WS_EX_CONTROLPARENT,
                0
            );
            SendMessageW(w.handle, WM_CLOSE, 0, 0);
            assert_ne!(IsWindow(w.handle), 0);
            assert_eq!(IsWindowVisible(w.handle), 0);
        }
    }
}
