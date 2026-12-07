//! Native, two-pane app/window membership editor. No enrollment or source-window actions.
use crate::{
    membership_model::{self, Answer, AppChoice},
    platform::{self, wide},
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
#[cfg(test)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::*,
        HiDpi::*,
        Input::KeyboardAndMouse::{EnableWindow, SetFocus},
        WindowsAndMessaging::*,
    },
};
const NAME: i32 = 11;
const APPS: i32 = 12;
const ALL: i32 = 13;
const SPECIFIC: i32 = 14;
const WINDOWS: i32 = 15;
const HINT: i32 = 16;
const SUMMARY: i32 = 17;
const LABEL: i32 = 18;
const ALL_SUMMARY: i32 = 19;
struct State {
    choices: Vec<AppChoice>,
    selected: usize,
    font: HFONT,
    dpi: u32,
    syncing: bool,
    allow_empty: bool,
    name_validation: Option<(crate::custom_groups::Book, Option<u64>)>,
    done: Option<Option<Answer>>,
    visuals: crate::appearance::Style,
}
impl Drop for State {
    fn drop(&mut self) {
        if !self.font.is_null() {
            unsafe {
                DeleteObject(self.font);
            }
        }
    }
}
impl State {
    unsafe fn capture(&mut self, h: HWND) {
        if self.syncing {
            return;
        }
        let Some(app) = self.choices.get_mut(self.selected) else {
            return;
        };
        if app.all {
            return;
        }
        for (i, window) in app.windows.iter_mut().enumerate() {
            window.selected = (SendMessageW(
                GetDlgItem(h, WINDOWS),
                LVM_GETITEMSTATE,
                i,
                LVIS_STATEIMAGEMASK as isize,
            ) >> 12)
                == 2;
        }
    }
    unsafe fn summary(&self, h: HWND) {
        let apps = self.choices.iter().filter(|a| a.all).count();
        let windows = self
            .choices
            .iter()
            .filter(|a| !a.all)
            .flat_map(|a| &a.windows)
            .filter(|w| w.selected)
            .count();
        SetWindowTextW(GetDlgItem(h,SUMMARY),wide(&format!("{apps} app rules · {windows} specific windows. Existing window layouts are preserved.")).as_ptr());
    }
    unsafe fn render(&mut self, h: HWND, rebuild: bool) {
        self.syncing = true;
        if rebuild {
            SendMessageW(GetDlgItem(h, APPS), LB_RESETCONTENT, 0, 0);
            for app in &self.choices {
                SendMessageW(
                    GetDlgItem(h, APPS),
                    LB_ADDSTRING,
                    0,
                    wide(&app.label()).as_ptr() as isize,
                );
            }
            SendMessageW(GetDlgItem(h, APPS), LB_SETCURSEL, self.selected, 0);
        }
        let list = GetDlgItem(h, WINDOWS);
        ShowWindow(list, SW_HIDE);
        SendMessageW(list, LVM_DELETEALLITEMS, 0, 0);
        SendMessageW(list, LVM_DELETECOLUMN, 0, 0);
        if let Some(app) = self.choices.get(self.selected) {
            let labels = app
                .windows
                .iter()
                .map(|w| w.title.clone())
                .collect::<Vec<_>>();
            let selected = app
                .windows
                .iter()
                .enumerate()
                .filter(|(_, w)| app.all || w.selected)
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            crate::dialogs::populate_checklist(list, &labels, Some(&selected));
            SendMessageW(GetDlgItem(h, ALL), BM_SETCHECK, usize::from(app.all), 0);
            SendMessageW(
                GetDlgItem(h, SPECIFIC),
                BM_SETCHECK,
                usize::from(!app.all),
                0,
            );
            EnableWindow(
                GetDlgItem(h, ALL),
                i32::from(crate::app_identity::valid(&app.app.app_key)),
            );
            EnableWindow(GetDlgItem(h, SPECIFIC), 1);
            EnableWindow(list, i32::from(!app.all));
            ShowWindow(list, if app.all { SW_HIDE } else { SW_SHOWNA });
            ShowWindow(
                GetDlgItem(h, ALL_SUMMARY),
                if app.all { SW_SHOWNA } else { SW_HIDE },
            );
            let hint = if app.all {
                "All eligible open windows of this app belong to the group, including future windows. Minimizing parks a window without removing the app. Closed apps are not launched."
            } else {
                "Check the exact windows to save. Closed saved windows keep their placeholders. Minimizing removes a specific window from the active group."
            };
            let text = format!(
                "{}\r\n{}\r\n{}",
                app.app.name,
                if app.windows.is_empty() {
                    "No eligible windows are open. The app will not be launched."
                } else {
                    &app.app.app_key
                },
                hint
            );
            SetWindowTextW(GetDlgItem(h, HINT), wide(&text).as_ptr());
        } else {
            SetWindowTextW(
                GetDlgItem(h, HINT),
                wide("No apps available. Open or stage an app, then reopen this editor.").as_ptr(),
            );
            EnableWindow(GetDlgItem(h, ALL), 0);
            EnableWindow(GetDlgItem(h, SPECIFIC), 0);
            EnableWindow(list, 0);
            ShowWindow(GetDlgItem(h, ALL_SUMMARY), SW_HIDE);
        }
        self.summary(h);
        self.syncing = false;
        self.layout(h);
    }
    unsafe fn layout(&mut self, h: HWND) {
        self.visuals.style_list_view(GetDlgItem(h, WINDOWS));
        let dpi = GetDpiForWindow(h).max(96);
        let scale = dpi as f64 / 96.;
        let px = |v: i32| (v as f64 * scale).round() as i32;
        if self.dpi != dpi || self.font.is_null() {
            let old = self.font;
            self.dpi = dpi;
            self.font = CreateFontW(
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
            for id in [
                NAME,
                APPS,
                ALL,
                SPECIFIC,
                WINDOWS,
                ALL_SUMMARY,
                HINT,
                SUMMARY,
                LABEL,
                1,
                2,
            ] {
                SendMessageW(GetDlgItem(h, id), WM_SETFONT, self.font as usize, 1);
            }
            if !old.is_null() {
                DeleteObject(old);
            }
        }
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let left = (r.right / 3).max(px(140)).min(px(250));
        let right = left + px(24);
        let width = (r.right - right - px(12)).max(1);
        for (id, x, y, w, height) in [
            (LABEL, px(12), px(12), px(90), px(24)),
            (NAME, px(104), px(10), r.right - px(116), px(28)),
            (APPS, px(12), px(52), left, (r.bottom - px(150)).max(1)),
            (ALL, right, px(52), width, px(26)),
            (SPECIFIC, right, px(84), width, px(26)),
            (HINT, right, px(116), width, px(108)),
            (WINDOWS, right, px(232), width, (r.bottom - px(330)).max(1)),
            (
                ALL_SUMMARY,
                right,
                px(232),
                width,
                (r.bottom - px(330)).max(1),
            ),
            (SUMMARY, px(12), r.bottom - px(88), r.right - px(24), px(36)),
            (1, r.right - px(260), r.bottom - px(44), px(148), px(32)),
            (2, r.right - px(102), r.bottom - px(44), px(90), px(32)),
        ] {
            MoveWindow(GetDlgItem(h, id), x, y, w.max(1), height.max(1), 1);
        }
        SendMessageW(
            GetDlgItem(h, WINDOWS),
            LVM_SETCOLUMNWIDTH,
            0,
            (width - px(28)).max(px(80)) as isize,
        );
        InvalidateRect(h, null(), 1);
    }
}
unsafe fn create(
    owner: HWND,
    name: &str,
    choices: Vec<AppChoice>,
    editing: bool,
) -> Result<(HWND, Box<RefCell<State>>), String> {
    let instance = GetModuleHandleW(null());
    let class = wide("SideStage.GroupMembershipEditor");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: instance,
        hIcon: platform::app_icon(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: GetSysColorBrush(COLOR_WINDOW),
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return Err(platform::err("Register membership editor"));
    }
    let state = Box::new(RefCell::new(State {
        choices,
        selected: 0,
        font: null_mut(),
        dpi: 0,
        syncing: true,
        allow_empty: editing,
        name_validation: None,
        done: None,
        visuals: crate::appearance::Style::new(false),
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
    let px = |v: f64| (v * scale).round() as i32;
    let width = px(760.).min((info.rcWork.right - info.rcWork.left - 24).max(1));
    let height = px(620.).min((info.rcWork.bottom - info.rcWork.top - 24).max(1));
    let h = CreateWindowExW(
        WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT,
        class.as_ptr(),
        wide(if editing {
            "SideStage — Edit group members"
        } else {
            "SideStage — Create custom group"
        })
        .as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        info.rcWork.left + 12,
        info.rcWork.top + 12,
        width,
        height,
        owner,
        null_mut(),
        instance,
        &*state as *const RefCell<State> as _,
    );
    if h.is_null() {
        return Err(platform::err("Create membership editor"));
    }
    for (id, class, label, style) in [
        (LABEL, "STATIC", "Group name", 0),
        (
            NAME,
            "EDIT",
            name,
            WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
        ),
        (
            APPS,
            "LISTBOX",
            "",
            WS_TABSTOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32,
        ),
        (
            ALL,
            "BUTTON",
            "All windows (including future windows)",
            WS_TABSTOP | WS_GROUP | BS_AUTORADIOBUTTON as u32,
        ),
        (
            SPECIFIC,
            "BUTTON",
            "Specific windows",
            WS_TABSTOP | BS_AUTORADIOBUTTON as u32,
        ),
        (
            HINT,
            "EDIT",
            "",
            WS_TABSTOP
                | WS_VSCROLL
                | ES_MULTILINE as u32
                | ES_READONLY as u32
                | ES_AUTOVSCROLL as u32,
        ),
        (SUMMARY, "STATIC", "", 0),
        (ALL_SUMMARY,"STATIC","All current and future eligible windows are included.\r\n\r\nSwitch to Specific windows to choose individual windows.",0),
        (
            WINDOWS,
            "SysListView32",
            "",
            WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL,
        ),
        (
            1,
            "BUTTON",
            if editing {
                "Save members"
            } else {
                "Create group"
            },
            WS_TABSTOP | WS_GROUP | BS_DEFPUSHBUTTON as u32,
        ),
        (2, "BUTTON", "Cancel", WS_TABSTOP),
    ] {
        if CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(label).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            1,
            1,
            h,
            id as usize as HMENU,
            instance,
            null(),
        )
        .is_null()
        {
            DestroyWindow(h);
            return Err(platform::err("Create membership control"));
        }
    }
    SendMessageW(GetDlgItem(h, NAME), EM_SETLIMITTEXT, 64, 0);
    state.borrow_mut().visuals.attach(h);
    state.borrow_mut().render(h, true);
    Ok((h, state))
}
pub unsafe fn run(
    owner: HWND,
    name: &str,
    choices: Vec<AppChoice>,
    editing: bool,
    names: (&crate::custom_groups::Book, Option<u64>),
) -> Result<Option<Answer>, String> {
    let (h, state) = create(owner, name, choices, editing)?;
    state.borrow_mut().name_validation = Some((names.0.clone(), names.1));
    let mut modal = crate::modal_owner::Session::owned(owner, h);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(GetDlgItem(h, if editing { APPS } else { NAME }));
    let pump = modal.run(|| state.borrow().done.is_some());
    let answer = state.borrow_mut().done.take().flatten();
    modal.finish();
    pump?;
    Ok(answer)
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(result) = crate::appearance::paint_solid(h, h, msg, w) {
        return result;
    }
    if let Some(result) = crate::appearance::handle(h, msg, w, l) {
        return result;
    }
    if msg == WM_NCCREATE {
        let create = &*(l as *const CREATESTRUCTW);
        SetWindowLongPtrW(h, GWLP_USERDATA, create.lpCreateParams as isize);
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
        limits.ptMinTrackSize.x = ((540. * scale) as i32).min(info.rcWork.right - info.rcWork.left);
        limits.ptMinTrackSize.y = ((450. * scale) as i32).min(info.rcWork.bottom - info.rcWork.top);
        return 0;
    }
    if msg == WM_DPICHANGED {
        let r = &*(l as *const RECT);
        SetWindowPos(
            h,
            null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        return 0;
    }
    if matches!(msg, WM_THEMECHANGED | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE) {
        if let Ok(state) = (*ptr).try_borrow() {
            state.visuals.style_list_view(GetDlgItem(h, WINDOWS));
        }
    }
    // DefWindowProc handles SC_CLOSE by synchronously sending WM_CLOSE. Never
    // retain a state borrow across that call, or the nested close bypasses our loop.
    if !matches!(
        msg,
        WM_SIZE | WM_CLOSE | WM_COMMAND | WM_NOTIFY | WM_NCDESTROY
    ) {
        return DefWindowProcW(h, msg, w, l);
    }
    let Ok(mut state) = (*ptr).try_borrow_mut() else {
        return DefWindowProcW(h, msg, w, l);
    };
    match msg {
        WM_SIZE => {
            state.layout(h);
            0
        }
        WM_CLOSE => {
            crate::modal_owner::complete(&mut state.done, None);
            PostMessageW(h, WM_NULL, 0, 0);
            0
        }
        WM_COMMAND => {
            let id = (w & 0xffff) as i32;
            let notification = (w >> 16) as u32;
            if state.syncing {
                return 0;
            }
            if id == 2 && notification == BN_CLICKED {
                crate::modal_owner::complete(&mut state.done, None);
                return 0;
            }
            if id == APPS && notification == LBN_SELCHANGE {
                state.capture(h);
                let index = SendMessageW(GetDlgItem(h, APPS), LB_GETCURSEL, 0, 0);
                if index >= 0 {
                    state.selected = index as usize;
                    state.render(h, false);
                }
                return 0;
            }
            if [ALL, SPECIFIC].contains(&id) && notification == BN_CLICKED {
                state.capture(h);
                let index = state.selected;
                if let Some(app) = state.choices.get_mut(index) {
                    app.set_all(id == ALL);
                }
                state.render(h, true);
                return 0;
            }
            if id == 1 && notification == BN_CLICKED {
                state.capture(h);
                let mut text = vec![0u16; GetWindowTextLengthW(GetDlgItem(h, NAME)) as usize + 1];
                let n = GetWindowTextW(GetDlgItem(h, NAME), text.as_mut_ptr(), text.len() as i32);
                let name = String::from_utf16_lossy(&text[..n.max(0) as usize]);
                if let Some((book, id)) = &state.name_validation {
                    if let Err(error) = book.name(&name, *id) {
                        SetWindowTextW(GetDlgItem(h, SUMMARY), wide(&error).as_ptr());
                        return 0;
                    }
                }
                match membership_model::answer(&name, &state.choices, state.allow_empty) {
                    Ok(answer) => crate::modal_owner::complete(&mut state.done, Some(answer)),
                    Err(error) => {
                        SetWindowTextW(GetDlgItem(h, SUMMARY), wide(&error).as_ptr());
                    }
                }
            }
            0
        }
        WM_NOTIFY => {
            if !state.syncing {
                state.capture(h);
                state.summary(h);
            }
            0
        }
        WM_NCDESTROY => {
            if state.done.is_none() {
                crate::modal_owner::complete(&mut state.done, None);
            }

            crate::modal_owner::detached(h);
            DefWindowProcW(h, msg, w, l)
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn choice(all: bool) -> AppChoice {
        AppChoice {
            app: crate::custom_groups::AppMember {
                name: "Editor".into(),
                app_key: r"C:\Apps\Editor.exe".into(),
            },
            all,
            windows: vec![crate::membership_model::WindowChoice {
                handle: 1,
                title: "Document".into(),
                selected: true,
            }],
        }
    }
    #[test]
    fn hidden_editor_keeps_initial_selection_and_focus_does_not_cancel() {
        unsafe {
            let (h, state) = create(null_mut(), "Work", vec![choice(false)], true).unwrap();
            assert_eq!(IsWindowVisible(h), 0);
            assert!(state.borrow().choices[0].windows[0].selected);
            SendMessageW(h, WM_COMMAND, 2 | ((BN_SETFOCUS as usize) << 16), 0);
            assert!(state.borrow().done.is_none());
            SendMessageW(h, WM_CLOSE, 0, 0);
            assert!(matches!(state.borrow().done, Some(None)));
            DestroyWindow(h);
        }
    }
    #[test]
    fn native_mode_switch_and_save_use_the_shared_membership_selection() {
        unsafe {
            let (h, state) = create(null_mut(), "Work", vec![choice(false)], true).unwrap();
            SendMessageW(h, WM_COMMAND, ALL as usize, 0);
            assert!(state.borrow().choices[0].all);
            assert_eq!(IsWindowEnabled(GetDlgItem(h, WINDOWS)), 0);
            SendMessageW(h, WM_COMMAND, SPECIFIC as usize, 0);
            assert!(!state.borrow().choices[0].all);
            assert!(state.borrow().choices[0].windows[0].selected);
            SendMessageW(h, WM_COMMAND, ALL as usize, 0);
            SendMessageW(h, WM_COMMAND, 1, 0);
            let result = state.borrow_mut().done.take().flatten().unwrap();
            assert_eq!(result.apps.len(), 1);
            assert!(result.windows.is_empty());
            DestroyWindow(h);
        }
    }
}

#[cfg(test)]
mod lifecycle_regressions {
    use super::*;
    #[test]
    fn system_close_ends_modal_state_before_destroying_the_editor_and_restores_owner() {
        unsafe {
            let (owner, owner_state) = create(null_mut(), "Owner", Vec::new(), true).unwrap();
            let (h, state) = create(owner, "Work", Vec::new(), true).unwrap();
            {
                let mut guard = crate::modal_owner::ModalOwner::new(owner);
                assert_eq!(IsWindowEnabled(owner), 0);
                SendMessageW(h, WM_SYSCOMMAND, SC_CLOSE as usize, 0);
                assert!(matches!(state.borrow().done, Some(None)));
                assert_ne!(IsWindow(h), 0);
                guard.restore();
                assert_ne!(IsWindowEnabled(owner), 0);
                DestroyWindow(h);
            }
            assert_ne!(IsWindowEnabled(owner), 0);
            DestroyWindow(owner);
            drop(owner_state);
        }
    }
    #[test]
    fn help_is_readonly_multiline_scrollable_and_list_palette_matches_the_window() {
        unsafe {
            let (h, state) = create(null_mut(), "Work", Vec::new(), true).unwrap();
            let help = GetDlgItem(h, HINT);
            let style = GetWindowLongPtrW(help, GWL_STYLE) as u32;
            assert_ne!(style & WS_VSCROLL, 0);
            assert_ne!(style & ES_MULTILINE as u32, 0);
            assert_ne!(style & ES_READONLY as u32, 0);
            let text = (0..100)
                .map(|i| format!("Help line {i}\r\n"))
                .collect::<String>();
            SetWindowTextW(help, wide(&text).as_ptr());
            SendMessageW(help, EM_LINESCROLL, 0, 80);
            assert!(SendMessageW(help, EM_GETFIRSTVISIBLELINE, 0, 0) > 0);
            let brush = state.borrow().visuals.panel();
            let mut info = LOGBRUSH::default();
            GetObjectW(
                brush,
                std::mem::size_of::<LOGBRUSH>() as i32,
                &mut info as *mut _ as _,
            );
            assert_eq!(
                SendMessageW(GetDlgItem(h, WINDOWS), LVM_GETBKCOLOR, 0, 0) as u32,
                info.lbColor
            );
            assert_eq!(
                SendMessageW(GetDlgItem(h, WINDOWS), LVM_GETTEXTCOLOR, 0, 0) as u32,
                state.borrow().visuals.text()
            );
            DestroyWindow(h);
        }
    }
    #[test]
    fn owner_guard_preserves_a_previously_disabled_owner() {
        unsafe {
            let (owner, _state) = create(null_mut(), "Owner", Vec::new(), true).unwrap();
            EnableWindow(owner, 0);
            {
                let _guard = crate::modal_owner::ModalOwner::new(owner);
            }
            assert_eq!(IsWindowEnabled(owner), 0);
            EnableWindow(owner, 1);
            DestroyWindow(owner);
        }
    }
}

#[cfg(test)]
mod selection_visibility_tests {
    use super::*;
    #[test]
    fn all_windows_shows_explanation_and_specific_windows_shows_checklist() {
        unsafe {
            let choices = vec![AppChoice {
                app: crate::custom_groups::AppMember {
                    name: "Editor".into(),
                    app_key: r"C:\Apps\Editor.exe".into(),
                },
                all: true,
                windows: vec![crate::membership_model::WindowChoice {
                    handle: 1,
                    title: "Document".into(),
                    selected: true,
                }],
            }];
            let (h, state) = create(null_mut(), "Work", choices, true).unwrap();
            let shown =
                |id| GetWindowLongPtrW(GetDlgItem(h, id), GWL_STYLE) as u32 & WS_VISIBLE != 0;
            assert!(!shown(WINDOWS));
            assert!(shown(ALL_SUMMARY));
            SendMessageW(h, WM_COMMAND, SPECIFIC as usize, 0);
            assert!(shown(WINDOWS));
            assert!(!shown(ALL_SUMMARY));
            assert!(state.borrow().choices[0].windows[0].selected);
            SendMessageW(h, WM_COMMAND, ALL as usize, 0);
            assert!(!shown(WINDOWS));
            assert!(shown(ALL_SUMMARY));
            DestroyWindow(h);
        }
    }
}

#[cfg(test)]
mod rename_tests {
    use super::*;
    #[test]
    fn editing_name_is_writable_and_duplicate_validation_keeps_dialog_open() {
        unsafe {
            let mut book = crate::custom_groups::Book::default();
            let app = crate::custom_groups::AppMember {
                name: "Editor".into(),
                app_key: r"C:\Apps\editor.exe".into(),
            };
            let id = book
                .create_mixed("Work", vec![], vec![app.clone()])
                .unwrap();
            book.create_mixed("Other", vec![], vec![app]).unwrap();
            let (h, state) = create(null_mut(), "Work", vec![], true).unwrap();
            state.borrow_mut().name_validation = Some((book, Some(id)));
            let name = GetDlgItem(h, NAME);
            assert_eq!(
                GetWindowLongW(name, GWL_STYLE) as u32 & ES_READONLY as u32,
                0
            );
            for invalid in ["", "Other", " other "] {
                SetWindowTextW(name, wide(invalid).as_ptr());
                SendMessageW(h, WM_COMMAND, 1, 0);
                assert!(state.borrow().done.is_none());
                assert!(GetWindowTextLengthW(GetDlgItem(h, SUMMARY)) > 0);
            }
            SetWindowTextW(name, wide(" New work ").as_ptr());
            SendMessageW(h, WM_COMMAND, 1, 0);
            let answer = state.borrow_mut().done.take().flatten().unwrap();
            assert_eq!(answer.name, "New work");
            assert!(answer.windows.is_empty() && answer.apps.is_empty());
            DestroyWindow(h);
        }
    }
    #[test]
    fn cancelling_edited_name_never_returns_a_save_answer() {
        unsafe {
            for (msg, w) in [
                (WM_COMMAND, 2),
                (WM_CLOSE, 0),
                (WM_SYSCOMMAND, SC_CLOSE as usize),
            ] {
                let (h, state) = create(null_mut(), "Work", vec![], true).unwrap();
                SetWindowTextW(GetDlgItem(h, NAME), wide("Unsaved name").as_ptr());
                SendMessageW(h, msg, w, 0);
                assert!(matches!(state.borrow().done, Some(None)));
                DestroyWindow(h);
            }
        }
    }
}
