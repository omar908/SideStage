//! Focused native replacement picker. Every confirmation shares one bounds-checked path.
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
        Controls::*,
        HiDpi::*,
        Input::KeyboardAndMouse::{
            EnableWindow, IsWindowEnabled, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
const LIST: usize = 13;
const TITLE: usize = 10;
const GROUP: usize = 11;
const HINT: usize = 12;
const HOVER: u32 = WM_APP + 32;
pub struct Item {
    pub title: String,
    icon: HICON,
}
impl Item {
    pub fn icon_handle(&self) -> HICON {
        self.icon
    }
    pub unsafe fn new(title: String, icon: HICON) -> Self {
        Self {
            title,
            icon: CopyIcon(icon),
        }
    }
}
impl Drop for Item {
    fn drop(&mut self) {
        unsafe {
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
    }
}
struct State {
    visuals: crate::appearance::Style,
    tip: crate::title_tooltip::Tip,
    labels: Vec<String>,
    list: HWND,
    font: HFONT,
    images: HIMAGELIST,
    done: Option<Option<usize>>,
}
impl State {
    unsafe fn selected(&self) -> Option<usize> {
        let i = SendMessageW(
            self.list,
            LVM_GETNEXTITEM,
            usize::MAX,
            LVNI_SELECTED as isize,
        );
        (i >= 0 && (i as usize) < self.labels.len()).then_some(i as usize)
    }
    fn confirm(&mut self, index: Option<usize>) {
        if self.done.is_none() {
            if let Some(i) = index.filter(|i| *i < self.labels.len()) {
                self.done = Some(Some(i));
            }
        }
    }
    unsafe fn layout(&mut self, h: HWND) {
        let dpi = GetDpiForWindow(h).max(96);
        let px = |n: i32| (n as f64 * dpi as f64 / 96.).round() as i32;
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let width = (r.right - px(32)).max(1);
        let mut brush = LOGBRUSH::default();
        GetObjectW(
            crate::appearance::background_brush(h),
            std::mem::size_of::<LOGBRUSH>() as i32,
            &mut brush as *mut _ as _,
        );
        SendMessageW(self.list, LVM_SETBKCOLOR, 0, brush.lbColor as isize);
        SendMessageW(self.list, LVM_SETTEXTBKCOLOR, 0, brush.lbColor as isize);
        SendMessageW(self.list, LVM_SETTEXTCOLOR, 0, self.visuals.text() as isize);
        for (id, x, y, w, height) in [
            (TITLE, 16, 12, width, 48),
            (GROUP, 16, 62, width, 24),
            (HINT, 16, 90, width, 40),
            (LIST, 16, 136, width, (r.bottom - px(200)).max(px(40))),
        ] {
            MoveWindow(
                GetDlgItem(h, id as i32),
                px(x),
                px(y),
                w,
                if id == LIST { height } else { px(height) },
                0,
            );
        }
        MoveWindow(
            GetDlgItem(h, IDOK),
            r.right - px(254),
            r.bottom - px(48),
            px(138),
            px(32),
            0,
        );
        MoveWindow(
            GetDlgItem(h, IDCANCEL),
            r.right - px(104),
            r.bottom - px(48),
            px(88),
            px(32),
            0,
        );
        SendMessageW(
            self.list,
            LVM_SETCOLUMNWIDTH,
            0,
            (width - px(24)).max(1) as isize,
        );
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
        for id in [TITLE, GROUP, HINT, LIST, IDOK as usize, IDCANCEL as usize] {
            SendMessageW(GetDlgItem(h, id as i32), WM_SETFONT, font as usize, 0);
        }
        if !self.font.is_null() {
            DeleteObject(self.font);
        }
        self.font = font;
        RedrawWindow(
            h,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        );
    }
}
struct Picker {
    handle: HWND,
    state: Box<RefCell<State>>,
}
impl Drop for Picker {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
            let s = self.state.borrow();
            if !s.font.is_null() {
                DeleteObject(s.font);
            }
            if s.images != 0 {
                ImageList_Destroy(s.images);
            }
        }
    }
}
impl Picker {
    unsafe fn new(
        owner: HWND,
        group: &str,
        original: &str,
        items: &[Item],
    ) -> Result<Self, String> {
        let init = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES,
        };
        InitCommonControlsEx(&init);
        let instance = GetModuleHandleW(null());
        let class = wide("StageManagerPrototype.ReplacementPicker");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(platform::err("Register replacement picker"));
        }
        let state = Box::new(RefCell::new(State {
            visuals: crate::appearance::Style::new(false),
            tip: Default::default(),
            labels: items.iter().map(|i| i.title.clone()).collect(),
            list: null_mut(),
            font: null_mut(),
            images: 0,
            done: None,
        }));
        let scale = GetDpiForWindow(owner).max(96) as f64 / 96.;
        let mut m = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST), &mut m);
        let width = ((660. * scale) as i32)
            .min(m.rcWork.right - m.rcWork.left - 24)
            .max(250);
        let height = ((540. * scale) as i32)
            .min(m.rcWork.bottom - m.rcWork.top - 24)
            .max(250);
        let handle = CreateWindowExW(
            WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide("Replace closed window").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            m.rcWork.left + 12,
            m.rcWork.top + 12,
            width,
            height,
            owner,
            null_mut(),
            instance,
            &*state as *const RefCell<State> as _,
        );
        if handle.is_null() {
            return Err(platform::err("Create replacement picker"));
        }
        let picker = Self { handle, state };
        let controls:Vec<(usize,&str,String,u32)>=vec![
            (TITLE,"STATIC",format!("Replace: {original}"),SS_NOPREFIX),
            (GROUP,"STATIC",format!("Group: {group}"),SS_NOPREFIX),
            (HINT,"STATIC","Choose a staged window. Double-click, press Enter, or click Replace. The closed window's saved position and size are kept.".into(),SS_NOPREFIX),
            (LIST,"SysListView32",String::new(),WS_TABSTOP|WS_BORDER|LVS_REPORT|LVS_NOCOLUMNHEADER|LVS_SINGLESEL|LVS_SHAREIMAGELISTS),
            (IDOK as usize,"BUTTON","Replace".into(),WS_TABSTOP|BS_DEFPUSHBUTTON as u32),
            (IDCANCEL as usize,"BUTTON","Cancel".into(),WS_TABSTOP|BS_PUSHBUTTON as u32),
        ];
        for (id, class, text, style) in controls {
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(&text).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | style,
                0,
                0,
                1,
                1,
                handle,
                id as HMENU,
                instance,
                null(),
            );
            if child.is_null() {
                return Err(platform::err("Create replacement control"));
            }
        }

        {
            let mut s = picker.state.borrow_mut();
            s.list = GetDlgItem(handle, LIST as i32);
            SendMessageW(
                s.list,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                0,
                (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
            );
            let column = LVCOLUMNW {
                mask: LVCF_WIDTH,
                cx: 400,
                ..Default::default()
            };
            SendMessageW(s.list, LVM_INSERTCOLUMNW, 0, &column as *const _ as isize);
            let size = (24. * scale).round() as i32;
            s.images = ImageList_Create(
                size,
                size,
                ILC_COLOR32 | ILC_MASK,
                items.len().max(1) as i32,
                1,
            );
            SendMessageW(
                s.list,
                LVM_SETIMAGELIST,
                LVSIL_SMALL as usize,
                s.images as isize,
            );
            for (i, item) in items.iter().enumerate() {
                let icon = if item.icon.is_null() {
                    LoadIconW(null_mut(), IDI_APPLICATION)
                } else {
                    item.icon
                };
                let image = ImageList_ReplaceIcon(s.images, -1, icon);
                let text = wide(&item.title);
                let row = LVITEMW {
                    mask: LVIF_TEXT | LVIF_IMAGE,
                    iItem: i as i32,
                    iImage: image,
                    pszText: text.as_ptr() as _,
                    ..Default::default()
                };
                SendMessageW(s.list, LVM_INSERTITEMW, 0, &row as *const _ as isize);
            }
            SetWindowSubclass(s.list, Some(list_proc), LIST, handle as usize);
            s.visuals.attach(handle);
            s.layout(handle);
            EnableWindow(GetDlgItem(handle, IDOK), 0);
        }
        Ok(picker)
    }
}
pub unsafe fn show(
    owner: HWND,
    group: &str,
    original: &str,
    items: &[Item],
) -> Result<Option<usize>, String> {
    let picker = Picker::new(owner, group, original, items)?;
    let enabled = IsWindowEnabled(owner) != 0;
    if enabled {
        EnableWindow(owner, 0);
    }
    ShowWindow(picker.handle, SW_SHOW);
    SetForegroundWindow(picker.handle);
    SetFocus(picker.state.borrow().list);
    let mut quit = None;
    while picker.state.borrow().done.is_none() {
        let mut msg = std::mem::zeroed();
        let result = GetMessageW(&mut msg, null_mut(), 0, 0);
        if result <= 0 {
            if result == 0 {
                quit = Some(msg.wParam);
            }
            break;
        }
        if IsDialogMessageW(picker.handle, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let answer = picker.state.borrow_mut().done.take().flatten();
    if enabled && IsWindow(owner) != 0 {
        EnableWindow(owner, 1);
        SetForegroundWindow(owner);
    }
    drop(picker);
    if let Some(code) = quit {
        PostQuitMessage(code as i32);
    }
    Ok(answer)
}
unsafe extern "system" fn list_proc(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    parent: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(list_proc), id);
    }
    if msg == WM_MOUSEMOVE {
        PostMessageW(parent as HWND, HOVER, 0, l);
        let mut tracking = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: h,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut tracking);
    }
    if msg == WM_MOUSELEAVE {
        PostMessageW(parent as HWND, HOVER, 1, 0);
    }
    DefSubclassProc(h, msg, w, l)
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(v) = crate::appearance::paint_solid(h, h, msg, w) {
        return v;
    }
    if let Some(v) = crate::appearance::handle(h, msg, w, l) {
        return v;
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
        let dpi = GetDpiForWindow(h).max(96) as f64 / 96.;
        let mut m = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
        let limits = &mut *(l as *mut MINMAXINFO);
        limits.ptMinTrackSize.x = ((420. * dpi) as i32).min(m.rcWork.right - m.rcWork.left);
        limits.ptMinTrackSize.y = ((360. * dpi) as i32).min(m.rcWork.bottom - m.rcWork.top);
        return 0;
    }
    if let Ok(mut s) = (*ptr).try_borrow_mut() {
        match msg {
            WM_CLOSE => {
                s.done = Some(None);
                return 0;
            }
            WM_COMMAND => {
                if (w >> 16) as u32 != BN_CLICKED {
                    return 0;
                }
                match w & 0xffff {
                    x if x == IDOK as usize => {
                        let selected = s.selected();
                        s.confirm(selected);
                    }
                    x if x == IDCANCEL as usize => s.done = Some(None),
                    _ => {}
                }
                return 0;
            }
            WM_NOTIFY => {
                let hdr = std::ptr::read_unaligned(l as *const NMHDR);
                if hdr.hwndFrom == s.list {
                    if hdr.code == NM_DBLCLK {
                        let row = std::ptr::read_unaligned(l as *const NMITEMACTIVATE);
                        s.confirm((row.iItem >= 0).then_some(row.iItem as usize));
                    } else if hdr.code == LVN_KEYDOWN {
                        let key = std::ptr::read_unaligned(l as *const NMLVKEYDOWN);
                        if key.wVKey == 13 {
                            let selected = s.selected();
                            s.confirm(selected);
                        }
                    } else if hdr.code == LVN_ITEMCHANGED {
                        EnableWindow(GetDlgItem(h, IDOK), s.selected().is_some().into());
                    }
                }
                return 0;
            }
            WM_THEMECHANGED | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
                if !s.list.is_null() {
                    s.layout(h);
                }
                return 0;
            }
            WM_SIZE => {
                if !s.list.is_null() {
                    s.layout(h);
                }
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
            HOVER => {
                if w == 1 {
                    s.tip.hide();
                } else {
                    let mut hit = LVHITTESTINFO {
                        pt: POINT {
                            x: (l as u16) as i16 as i32,
                            y: ((l >> 16) as u16) as i16 as i32,
                        },
                        ..Default::default()
                    };
                    let row = SendMessageW(s.list, LVM_HITTEST, 0, &mut hit as *mut _ as isize);
                    if let Some(title) = (row >= 0)
                        .then(|| s.labels.get(row as usize))
                        .flatten()
                        .cloned()
                    {
                        s.tip.show(h, &title);
                    } else {
                        s.tip.hide();
                    }
                }
                return 0;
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
    fn double_click_and_button_share_confirmation_and_blank_space_cannot_confirm() {
        unsafe {
            let items = vec![
                Item::new("One".into(), null_mut()),
                Item::new("Two".into(), null_mut()),
            ];
            let picker = Picker::new(null_mut(), "Group", "Closed title", &items).unwrap();
            let list = picker.state.borrow().list;
            let mut row = NMITEMACTIVATE {
                hdr: NMHDR {
                    hwndFrom: list,
                    idFrom: LIST,
                    code: NM_DBLCLK,
                },
                iItem: -1,
                ..Default::default()
            };
            SendMessageW(picker.handle, WM_NOTIFY, LIST, &mut row as *mut _ as isize);
            assert!(picker.state.borrow().done.is_none());
            row.iItem = 1;
            SendMessageW(picker.handle, WM_NOTIFY, LIST, &mut row as *mut _ as isize);
            assert_eq!(picker.state.borrow().done, Some(Some(1)));
        }
    }
    #[test]
    fn enter_and_replace_confirm_the_selected_row_without_confirming_focus() {
        unsafe {
            for enter in [false, true] {
                let items = vec![Item::new("Candidate".into(), null_mut())];
                let picker = Picker::new(null_mut(), "Group", "Closed", &items).unwrap();
                let list = picker.state.borrow().list;
                let row = LVITEMW {
                    stateMask: LVIS_SELECTED | LVIS_FOCUSED,
                    state: LVIS_SELECTED | LVIS_FOCUSED,
                    ..Default::default()
                };
                SendMessageW(list, LVM_SETITEMSTATE, 0, &row as *const _ as isize);
                SendMessageW(
                    picker.handle,
                    WM_COMMAND,
                    IDOK as usize | ((BN_SETFOCUS as usize) << 16),
                    0,
                );
                assert!(picker.state.borrow().done.is_none());
                if enter {
                    let mut key = NMLVKEYDOWN {
                        hdr: NMHDR {
                            hwndFrom: list,
                            idFrom: LIST,
                            code: LVN_KEYDOWN,
                        },
                        wVKey: 13,
                        ..Default::default()
                    };
                    SendMessageW(picker.handle, WM_NOTIFY, LIST, &mut key as *mut _ as isize);
                } else {
                    SendMessageW(picker.handle, WM_COMMAND, IDOK as usize, 0);
                }
                assert_eq!(picker.state.borrow().done, Some(Some(0)));
            }
        }
    }
    #[test]
    fn candidate_text_and_original_title_are_preserved() {
        unsafe {
            let title = format!("Full title {} 漢字", "long ".repeat(100));
            let items = vec![Item::new(title.clone(), null_mut())];
            let picker = Picker::new(null_mut(), "My group", "Old window", &items).unwrap();
            assert_eq!(picker.state.borrow().labels[0], title);
            assert_eq!(
                platform::title(GetDlgItem(picker.handle, TITLE as i32)),
                "Replace: Old window"
            );
            assert_eq!(
                platform::title(GetDlgItem(picker.handle, GROUP as i32)),
                "Group: My group"
            );
        }
    }
}
