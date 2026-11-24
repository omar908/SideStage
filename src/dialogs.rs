//! Short-lived native menus/prompts. Call with no sidebar state borrow held.
use crate::platform::{self, wide};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, SystemServices::SS_NOPREFIX},
    UI::{
        Controls::EM_SETSEL,
        HiDpi::*,
        Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled, SetFocus},
        WindowsAndMessaging::*,
    },
};
pub enum Item {
    Action(u32, String, bool),
    Submenu(String, Vec<Item>),
    Separator,
    Disabled(String),
}
unsafe fn menu(items: &[Item]) -> Result<HMENU, String> {
    let h = CreatePopupMenu();
    if h.is_null() {
        return Err(platform::err("Create group menu"));
    }
    for item in items {
        let ok = match item {
            Item::Action(id, label, checked) => AppendMenuW(
                h,
                MF_STRING | if *checked { MF_CHECKED } else { 0 },
                *id as usize,
                wide(&label.replace('&', "&&")).as_ptr(),
            ),
            Item::Disabled(label) => AppendMenuW(h, MF_STRING | MF_GRAYED, 0, wide(label).as_ptr()),
            Item::Separator => AppendMenuW(h, MF_SEPARATOR, 0, null()),
            Item::Submenu(label, children) => {
                let child = match menu(children) {
                    Ok(c) => c,
                    Err(e) => {
                        DestroyMenu(h);
                        return Err(e);
                    }
                };
                let ok = AppendMenuW(
                    h,
                    MF_POPUP,
                    child as usize,
                    wide(&label.replace('&', "&&")).as_ptr(),
                );
                if ok == 0 {
                    DestroyMenu(child);
                }
                ok
            }
        };
        if ok == 0 {
            DestroyMenu(h);
            return Err(platform::err("Populate group menu"));
        }
    }
    Ok(h)
}
pub unsafe fn popup(owner: HWND, items: &[Item], point: POINT) -> Result<u32, String> {
    let h = menu(items)?;
    SetForegroundWindow(owner);
    let choice = TrackPopupMenuEx(
        h,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        owner,
        null(),
    );
    DestroyMenu(h);
    PostMessageW(owner, WM_NULL, 0, 0);
    Ok(choice as u32)
}
type Validator = fn(&str) -> Result<(), String>;

pub struct Answer {
    pub name: String,
    pub selected: Vec<usize>,
}
struct State {
    edit: HWND,
    list: HWND,
    hint: HWND,
    ok: HWND,
    cancel: HWND,
    font: HFONT,
    count: usize,
    picker: bool,
    validate: Option<Validator>,
    done: Option<Option<Answer>>,
    dpi: u32,
}
impl State {
    unsafe fn layout(&mut self, h: HWND) {
        let dpi = GetDpiForWindow(h).max(96);
        let px = |v: i32| (v as f64 * dpi as f64 / 96.).round() as i32;
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let w = (r.right - px(20)).max(10);
        MoveWindow(GetDlgItem(h, 10), px(10), px(10), w, px(20), 1);
        MoveWindow(self.edit, px(10), px(34), w, px(28), 1);
        MoveWindow(self.hint, px(10), px(72), w, px(36), 1);
        if self.picker {
            MoveWindow(
                self.list,
                px(10),
                px(112),
                w,
                (r.bottom - px(170)).max(px(40)),
                1,
            );
        }
        MoveWindow(
            self.ok,
            (r.right - px(246)).max(px(10)),
            r.bottom - px(44),
            px(126),
            px(28),
            1,
        );
        MoveWindow(
            self.cancel,
            (r.right - px(110)).max(px(146)),
            r.bottom - px(44),
            px(100),
            px(28),
            1,
        );
        if dpi != self.dpi || self.font.is_null() {
            let font = CreateFontW(
                -px(14),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide("Segoe UI").as_ptr(),
            );
            for child in [
                GetDlgItem(h, 10),
                self.edit,
                self.hint,
                self.list,
                self.ok,
                self.cancel,
            ] {
                if !child.is_null() {
                    SendMessageW(child, WM_SETFONT, font as usize, 1);
                }
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            self.font = font;
            self.dpi = dpi;
        }
    }
}
pub unsafe fn prompt(
    owner: HWND,
    title: &str,
    initial: &str,
    items: Option<&[String]>,
) -> Result<Option<Answer>, String> {
    text_prompt(owner, title, initial, items, "Group name", None, None)
}
pub struct PromptLabels<'a> {
    pub field: &'a str,
    pub hint: Option<&'a str>,
    pub confirm: &'a str,
    pub readonly: bool,
}
/// Reuse the native prompt with a field-specific hint and validation policy.
pub unsafe fn text_prompt(
    owner: HWND,
    title: &str,
    initial: &str,
    items: Option<&[String]>,
    field: &str,
    hint: Option<&str>,
    validate: Option<Validator>,
) -> Result<Option<Answer>, String> {
    labelled_prompt(
        owner,
        title,
        initial,
        items,
        PromptLabels {
            field,
            hint,
            confirm: if items.is_some() {
                "Create group"
            } else {
                "Save"
            },
            readonly: false,
        },
        validate,
    )
}
pub unsafe fn labelled_prompt(
    owner: HWND,
    title: &str,
    initial: &str,
    items: Option<&[String]>,
    labels: PromptLabels<'_>,
    validate: Option<Validator>,
) -> Result<Option<Answer>, String> {
    let PromptLabels {
        field,
        hint,
        confirm,
        readonly,
    } = labels;
    let instance = GetModuleHandleW(null());
    let class = wide("StageManagerPrototype.GroupPrompt");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: GetSysColorBrush(COLOR_WINDOW),
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return Err(platform::err("Register group prompt"));
    }
    let state = Box::new(RefCell::new(State {
        validate,
        edit: null_mut(),
        list: null_mut(),
        hint: null_mut(),
        ok: null_mut(),
        cancel: null_mut(),
        font: null_mut(),
        count: items.map(|v| v.len()).unwrap_or(0),
        picker: items.is_some(),
        done: None,
        dpi: 0,
    }));
    let dpi = GetDpiForWindow(owner).max(96) as f64 / 96.;
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(
        MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
        &mut info,
    );
    let width = ((560. * dpi) as i32)
        .min(info.rcWork.right - info.rcWork.left - 16)
        .max(250);
    let height = (((if items.is_some() { 520. } else { 205. }) * dpi) as i32)
        .min(info.rcWork.bottom - info.rcWork.top - 16)
        .max(160);
    let h = CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        class.as_ptr(),
        wide(title).as_ptr(),
        WS_CAPTION | WS_SYSMENU | WS_THICKFRAME,
        info.rcWork.left + 8,
        info.rcWork.top + 8,
        width,
        height,
        owner,
        null_mut(),
        instance,
        &*state as *const RefCell<State> as _,
    );
    if h.is_null() {
        return Err(platform::err("Create group prompt"));
    }
    let create = |id: usize, class: &str, text: &str, style: u32| {
        CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            h,
            id as HMENU,
            instance,
            null(),
        )
    };
    create(10, "STATIC", field, SS_NOPREFIX);
    {
        let mut s = state.borrow_mut();
        s.edit = create(
            11,
            "EDIT",
            initial,
            WS_TABSTOP
                | WS_BORDER
                | ES_AUTOHSCROLL as u32
                | if readonly { ES_READONLY as u32 } else { 0 },
        );
        s.hint = create(
            12,
            "STATIC",
            if let Some(hint) = hint {
                hint
            } else if items.is_some() {
                "Selected windows will join this group. Click a row to include/exclude it; their layouts stay unchanged."
            } else {
                "Use a unique name (up to 64 characters)."
            },
            SS_NOPREFIX,
        );
        s.ok = create(
            IDOK as usize,
            "BUTTON",
            confirm,
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        );
        s.cancel = create(
            IDCANCEL as usize,
            "BUTTON",
            "Cancel",
            WS_TABSTOP | BS_PUSHBUTTON as u32,
        );
        if let Some(items) = items {
            s.list = create(
                13,
                "LISTBOX",
                "",
                WS_TABSTOP
                    | WS_BORDER
                    | WS_VSCROLL
                    | LBS_MULTIPLESEL as u32
                    | LBS_NOINTEGRALHEIGHT as u32,
            );
            for label in items {
                SendMessageW(s.list, LB_ADDSTRING, 0, wide(label).as_ptr() as isize);
            }
            SendMessageW(s.list, LB_SETSEL, 1, -1);
        }
        s.dpi = 0;
        s.layout(h);
    }
    if state.borrow().edit.is_null()
        || state.borrow().ok.is_null()
        || (items.is_some() && state.borrow().list.is_null())
    {
        DestroyWindow(h);
        if !state.borrow().font.is_null() {
            DeleteObject(state.borrow().font);
        }
        return Err(platform::err("Create group prompt controls"));
    }
    let was_enabled = IsWindowEnabled(owner) != 0;
    EnableWindow(owner, 0);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(state.borrow().edit);
    SendMessageW(state.borrow().edit, EM_SETSEL, 0, -1);
    let mut quit = None;
    loop {
        if state.borrow().done.is_some() || IsWindow(h) == 0 {
            break;
        }
        let mut msg = std::mem::zeroed();
        let result = GetMessageW(&mut msg, null_mut(), 0, 0);
        if result <= 0 {
            if result == 0 {
                quit = Some(msg.wParam);
            }
            break;
        }
        if IsDialogMessageW(h, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let answer = state.borrow_mut().done.take().flatten();
    if was_enabled && IsWindow(owner) != 0 {
        EnableWindow(owner, 1);
    }
    if IsWindow(h) != 0 {
        DestroyWindow(h);
    }
    if was_enabled && IsWindow(owner) != 0 {
        SetForegroundWindow(owner);
    }
    if !state.borrow().font.is_null() {
        DeleteObject(state.borrow().font);
    }
    if let Some(code) = quit {
        PostQuitMessage(code as i32);
    }
    Ok(answer)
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
    if msg == WM_GETMINMAXINFO {
        let picker = (*ptr).try_borrow().map(|s| s.picker).unwrap_or(false);
        let dpi = GetDpiForWindow(h).max(96) as f64 / 96.;
        let limits = &mut *(l as *mut MINMAXINFO);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
        limits.ptMinTrackSize.x = ((380. * dpi) as i32).min(info.rcWork.right - info.rcWork.left);
        limits.ptMinTrackSize.y = (((if picker { 360. } else { 205. }) * dpi) as i32)
            .min(info.rcWork.bottom - info.rcWork.top);
        return 0;
    }
    if let Ok(mut s) = (*ptr).try_borrow_mut() {
        match msg {
            WM_CLOSE => {
                s.done = Some(None);
                return 0;
            }
            WM_COMMAND if w & 0xffff == IDCANCEL as usize => {
                s.done = Some(None);
                return 0;
            }
            WM_COMMAND if w & 0xffff == IDOK as usize => {
                let mut text = vec![0u16; GetWindowTextLengthW(s.edit).max(0) as usize + 1];
                let n = GetWindowTextW(s.edit, text.as_mut_ptr(), text.len() as i32);
                let name = String::from_utf16_lossy(&text[..n.max(0) as usize])
                    .trim()
                    .to_string();
                let error = if let Some(validate) = s.validate {
                    validate(&name).err()
                } else if name.is_empty()
                    || name.chars().count() > 64
                    || name.chars().any(char::is_control)
                {
                    Some("Enter a name between 1 and 64 characters.".into())
                } else {
                    None
                };
                if let Some(error) = error {
                    SetWindowTextW(s.hint, wide(&error).as_ptr());
                    return 0;
                }
                let selected = (0..s.count)
                    .filter(|i| SendMessageW(s.list, LB_GETSEL, *i, 0) > 0)
                    .collect::<Vec<_>>();
                if s.picker && selected.is_empty() {
                    SetWindowTextW(s.hint, wide("Select at least one window.").as_ptr());
                    return 0;
                }
                s.done = Some(Some(Answer { name, selected }));
                return 0;
            }
            WM_SIZE => {
                if !s.edit.is_null() {
                    s.layout(h);
                }
                return 0;
            }
            _ => {}
        }
    }
    if msg == WM_DPICHANGED {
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
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.layout(h);
        }
        return 0;
    }
    DefWindowProcW(h, msg, w, l)
}
