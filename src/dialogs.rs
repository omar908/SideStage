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
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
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
    allow_empty: bool,
    single_selection: bool,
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
            SendMessageW(
                self.list,
                LVM_SETCOLUMNWIDTH,
                0,
                (w - px(24)).max(40) as isize,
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
    pub selected: Option<&'a [usize]>,
    pub allow_empty: bool,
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
            selected: None,
            allow_empty: false,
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
    run_prompt(owner, title, initial, items, labels, validate, false)
}
unsafe fn run_prompt(
    owner: HWND,
    title: &str,
    initial: &str,
    items: Option<&[String]>,
    labels: PromptLabels<'_>,
    validate: Option<Validator>,
    single_selection: bool,
) -> Result<Option<Answer>, String> {
    let (h, state) = create_prompt(
        owner,
        title,
        initial,
        items,
        labels,
        validate,
        single_selection,
    )?;
    let mut modal = crate::modal_owner::Session::owned(owner, h);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(if single_selection {
        state.borrow().list
    } else {
        state.borrow().edit
    });
    SendMessageW(state.borrow().edit, EM_SETSEL, 0, -1);
    let pump = modal.run(|| state.borrow().done.is_some());
    let answer = state.borrow_mut().done.take().flatten();
    modal.finish();
    if !state.borrow().font.is_null() {
        DeleteObject(state.borrow().font);
    }
    pump?;
    Ok(answer)
}
unsafe fn create_prompt(
    owner: HWND,
    title: &str,
    initial: &str,
    items: Option<&[String]>,
    labels: PromptLabels<'_>,
    validate: Option<Validator>,
    single_selection: bool,
) -> Result<(HWND, Box<RefCell<State>>), String> {
    let PromptLabels {
        field,
        hint,
        confirm,
        readonly,
        selected,
        allow_empty,
    } = labels;
    let init = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LISTVIEW_CLASSES,
    };
    InitCommonControlsEx(&init);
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
        allow_empty,
        single_selection,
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
                "SysListView32",
                "",
                WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL,
            );
            populate_checklist(s.list, items, selected);
            if single_selection {
                SendMessageW(
                    s.list,
                    LVM_SETEXTENDEDLISTVIEWSTYLE,
                    LVS_EX_CHECKBOXES as usize,
                    0,
                );
            }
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
    Ok((h, state))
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
        crate::modal_owner::detached(h);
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
                crate::modal_owner::complete(&mut s.done, None);
                return 0;
            }
            WM_COMMAND if w & 0xffff == IDCANCEL as usize => {
                crate::modal_owner::complete(&mut s.done, None);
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
                let selected = if s.single_selection {
                    selected_row(s.list)
                } else {
                    checked_rows(s.list, s.count)
                };
                if s.picker && !s.allow_empty && selected.is_empty() {
                    SetWindowTextW(s.hint, wide("Select at least one window.").as_ptr());
                    return 0;
                }
                crate::modal_owner::complete(&mut s.done, Some(Answer { name, selected }));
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

pub(crate) unsafe fn populate_checklist(list: HWND, items: &[String], selected: Option<&[usize]>) {
    SendMessageW(
        list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        (LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize,
    );
    let column = LVCOLUMNW {
        mask: LVCF_WIDTH,
        cx: 400,
        ..Default::default()
    };
    SendMessageW(list, LVM_INSERTCOLUMNW, 0, &column as *const _ as isize);
    for (i, label) in items.iter().enumerate() {
        let mut text = wide(label);
        let item = LVITEMW {
            mask: LVIF_TEXT | LVIF_STATE,
            iItem: i as i32,
            pszText: text.as_mut_ptr(),
            stateMask: LVIS_STATEIMAGEMASK,
            state: if selected.is_none_or(|set| set.contains(&i)) {
                2 << 12
            } else {
                1 << 12
            },
            ..Default::default()
        };
        SendMessageW(list, LVM_INSERTITEMW, 0, &item as *const _ as isize);
        // Checkbox style initializes inserted items unchecked; apply membership afterwards.
        SendMessageW(list, LVM_SETITEMSTATE, i, &item as *const _ as isize);
    }
}
unsafe fn selected_row(list: HWND) -> Vec<usize> {
    let row = SendMessageW(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    if row < 0 {
        vec![]
    } else {
        vec![row as usize]
    }
}
unsafe fn checked_rows(list: HWND, count: usize) -> Vec<usize> {
    (0..count)
        .filter(|i| {
            SendMessageW(list, LVM_GETITEMSTATE, *i, LVIS_STATEIMAGEMASK as isize) == (2 << 12)
        })
        .collect()
}
#[cfg(test)]
mod checklist_tests {
    use super::*;
    #[test]
    fn native_window_picker_requires_one_highlighted_row_and_keeps_checkboxes_out() {
        unsafe {
            let init = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_LISTVIEW_CLASSES,
            };
            InitCommonControlsEx(&init);
            let list = CreateWindowExW(
                0,
                wide("SysListView32").as_ptr(),
                wide("").as_ptr(),
                LVS_REPORT | LVS_SINGLESEL,
                0,
                0,
                400,
                200,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!list.is_null());
            populate_checklist(list, &["One".into(), "Two".into()], Some(&[]));
            SendMessageW(
                list,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                LVS_EX_CHECKBOXES as usize,
                0,
            );
            assert!(selected_row(list).is_empty());
            let state = LVITEMW {
                stateMask: LVIS_SELECTED,
                state: LVIS_SELECTED,
                ..Default::default()
            };
            SendMessageW(list, LVM_SETITEMSTATE, 0, &state as *const _ as isize);
            assert_eq!(selected_row(list), vec![0]);
            SendMessageW(list, LVM_SETITEMSTATE, 1, &state as *const _ as isize);
            assert_eq!(selected_row(list), vec![1]);
            assert_eq!(
                SendMessageW(list, LVM_GETEXTENDEDLISTVIEWSTYLE, 0, 0) as u32 & LVS_EX_CHECKBOXES,
                0
            );
            DestroyWindow(list);
        }
    }
    #[test]
    fn native_checkboxes_start_with_exact_membership_and_can_be_cleared() {
        unsafe {
            let init = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_LISTVIEW_CLASSES,
            };
            InitCommonControlsEx(&init);
            let instance = GetModuleHandleW(null());
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                200,
                200,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            let list = CreateWindowExW(
                0,
                wide("SysListView32").as_ptr(),
                wide("").as_ptr(),
                WS_CHILD | LVS_REPORT | LVS_SINGLESEL,
                0,
                0,
                180,
                180,
                owner,
                null_mut(),
                instance,
                null(),
            );
            assert!(!list.is_null());
            populate_checklist(list, &["New".into(), "Existing".into()], Some(&[1]));
            assert_eq!(checked_rows(list, 2), vec![1]);
            let state = LVITEMW {
                stateMask: LVIS_STATEIMAGEMASK,
                state: 1 << 12,
                ..Default::default()
            };
            SendMessageW(list, LVM_SETITEMSTATE, 1, &state as *const _ as isize);
            assert!(checked_rows(list, 2).is_empty());
            let state = LVITEMW {
                stateMask: LVIS_STATEIMAGEMASK,
                state: 2 << 12,
                ..Default::default()
            };
            SendMessageW(list, LVM_SETITEMSTATE, 0, &state as *const _ as isize);
            assert_eq!(checked_rows(list, 2), vec![0]);
            DestroyWindow(owner);
        }
    }
}

#[cfg(test)]
mod prompt_tests {
    use super::*;
    #[test]
    fn rename_prompt_saves_typed_name_and_persisted_group_identity() {
        unsafe {
            let (h, state) = create_prompt(
                null_mut(),
                "Rename custom group",
                "Workspace 1",
                None,
                PromptLabels {
                    field: "Group name",
                    hint: None,
                    confirm: "Save",
                    readonly: false,
                    selected: None,
                    allow_empty: false,
                },
                None,
                false,
            )
            .unwrap();
            let edit = state.borrow().edit;
            assert_eq!(
                GetWindowLongW(edit, GWL_STYLE) as u32 & ES_READONLY as u32,
                0
            );
            // Invalid names keep the real dialog open, so a user can correct them.
            SetWindowTextW(edit, wide("   ").as_ptr());
            SendMessageW(h, WM_COMMAND, IDOK as usize, 0);
            assert!(state.borrow().done.is_none());
            assert!(GetWindowTextLengthW(state.borrow().hint) > 0);
            SetWindowTextW(edit, wide("Renamed workspace").as_ptr());
            SendMessageW(h, WM_COMMAND, IDOK as usize, 0);
            let answer = state
                .borrow_mut()
                .done
                .take()
                .flatten()
                .expect("Save must complete rename");
            assert_eq!(answer.name, "Renamed workspace");
            assert!(answer.selected.is_empty());
            let mut book = crate::custom_groups::Book::default();
            let id = book
                .create_mixed(
                    "Workspace 1",
                    vec![],
                    vec![crate::custom_groups::AppMember {
                        name: "Editor".into(),
                        app_key: r"C:\Apps\editor.exe".into(),
                    }],
                )
                .unwrap();
            book.rename(id, &answer.name).unwrap();
            let restored: crate::custom_groups::Book =
                serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
            assert_eq!(restored.group(id).unwrap().name, "Renamed workspace");
            DestroyWindow(h);
            DeleteObject(state.borrow().font);
        }
    }
}
