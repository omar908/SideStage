//! Modeless app overview. It posts identity-checked actions to the sidebar.
mod spread_ui;
use crate::{
    platform::{self, wide},
    preview::{Backend, Renderer},
    spatial_model::{self, Member, Rect, Scene},
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        LibraryLoader::GetModuleHandleW,
        SystemServices::{SS_NOPREFIX, SS_OWNERDRAW},
    },
    UI::{
        Controls::WM_MOUSELEAVE,
        HiDpi::*,
        Input::KeyboardAndMouse::{
            EnableWindow, GetFocus, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
pub const ACTION: u32 = WM_APP + 5;
pub const PREFS_CHANGED: u32 = WM_APP + 9;
pub const OPEN_APP: usize = 1;
pub const OPEN_ONLY: usize = 2;
pub const PARK_ONE: usize = 3;
pub const EXCLUDE_APP: usize = 9;
pub const REMOVE_ONE: usize = 4;
pub const REMOVE_FROM_GROUP: usize = 5;
pub const ADD_TO_GROUP: usize = 6;
pub const CLOSE_ONE: usize = 7;
pub const REPLACE_CLOSED: usize = 8;
pub const EXCLUDE_APP_MESSAGE: u32 = WM_APP + 33;
pub const EDIT_GROUP_MEMBERS: u32 = WM_APP + 34;
pub const MANAGE_GROUP: u32 = WM_APP + 22;
pub const ADD_GROUP_WINDOW: u32 = WM_APP + 23;
pub const REPLACE_GROUP_WINDOW: u32 = WM_APP + 24;
const SPREAD: usize = 301;
const OPEN: usize = 302;
const ONLY: usize = 303;
const CLOSE: usize = 304;
const STATUS: usize = 305;
const WINDOWS: usize = 306;
const LIST_TOGGLE: usize = 307;
const GRID_SCROLL: usize = 308;
const EDIT_MEMBERS: usize = 311;
const GROUP_OPTIONS: usize = 309;
const ROW_REMOVE: usize = 310;
const EXTRA_ROW_REMOVE: usize = 10000;
const ROW_REPLACE: usize = 11000;
struct Entry {
    data: Member,
    renderer: Option<Renderer>,
}
struct State {
    owner: HWND,
    underlay: Option<crate::blur_peer::Window>,
    visuals: crate::appearance::Style,
    key: String,
    name: String,
    entries: Vec<Entry>,
    actions: Vec<spatial_model::Request>,
    monitors: Vec<Rect>,
    scene: Scene,
    backend: Backend,
    hover: Option<u64>,
    selected: Option<u64>,
    top: Option<u64>,
    spread: bool,
    spread_layout: Option<crate::spread_model::Layout>,
    spread_offset: i32,
    spread_wheel: i32,
    detail: crate::detail_preview::DetailPreview,
    visible: bool,
    font: HFONT,
    dpi: u32,
    list_members: Vec<(u64, u64, String)>,
    menu_open: bool,
    list_visible: bool,
    list_press: Option<(u64, u64)>,
    remove_target: Option<(u64, u64)>,
    row_removals: Vec<(HWND, Option<(u64, u64)>)>,
    row_replacements: Vec<(HWND, Option<(u64, u64)>)>,
    list_action_target: Option<(u64, u64)>,
    title_tip: crate::title_tooltip::Tip,
    title_target: Option<(u64, u64)>,
    title_surface: HWND,
    size_percent: u16,
}
pub struct Window {
    pub handle: HWND,
    state: Box<RefCell<State>>,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let instance = GetModuleHandleW(null());
        let class = wide("StageManagerPrototype.AppOverview");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(platform::err("Register app overview"));
        }
        let state = Box::new(RefCell::new(State {
            owner,
            underlay: None,
            visuals: crate::appearance::Style::new(true),
            key: String::new(),
            name: String::new(),
            entries: Vec::new(),
            actions: Vec::new(),
            monitors: Vec::new(),
            scene: Scene {
                monitors: Vec::new(),
                windows: Vec::new(),
            },
            backend: Backend::Dwm,
            hover: None,
            selected: None,
            top: None,
            spread: false,
            spread_layout: None,
            spread_offset: 0,
            spread_wheel: 0,
            detail: crate::detail_preview::DetailPreview::default(),
            visible: false,
            font: null_mut(),
            dpi: 0,
            list_members: Vec::new(),
            menu_open: false,
            list_visible: true,
            list_press: None,
            remove_target: None,
            row_removals: Vec::new(),
            row_replacements: Vec::new(),
            list_action_target: None,
            title_tip: Default::default(),
            title_target: None,
            title_surface: null_mut(),
            size_percent: 100,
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
        let width = ((900. * scale) as i32)
            .min(info.rcWork.right - info.rcWork.left - 24)
            .max(300);
        let height = ((640. * scale) as i32)
            .min(info.rcWork.bottom - info.rcWork.top - 24)
            .max(250);
        let handle = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("App overview").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            info.rcWork.left + 12,
            info.rcWork.top + 12,
            width,
            height,
            owner,
            null_mut(),
            instance,
            &*state as *const RefCell<State> as _,
        );
        if handle.is_null() {
            return Err(platform::err("Create app overview"));
        }
        for (id, label, style) in [
            (SPREAD, "Spread windows", BS_PUSHBUTTON as u32),
            (ONLY, "Open only this window", BS_DEFPUSHBUTTON as u32),
            (OPEN, "Open app", BS_PUSHBUTTON as u32),
            (LIST_TOGGLE, "Hide list", BS_PUSHBUTTON as u32),
            (GROUP_OPTIONS, "Group actions…", BS_PUSHBUTTON as u32),
            (EDIT_MEMBERS, "Edit members…", BS_PUSHBUTTON as u32),
            (ROW_REMOVE, "Remove", BS_PUSHBUTTON as u32),
            (STATUS, "", SS_NOPREFIX | SS_OWNERDRAW),
            (GRID_SCROLL, "", SBS_VERT as u32),
            (
                WINDOWS,
                "",
                LBS_NOTIFY as u32
                    | LBS_NOINTEGRALHEIGHT as u32
                    | LBS_OWNERDRAWFIXED as u32
                    | LBS_HASSTRINGS as u32
                    | WS_VSCROLL
                    | WS_BORDER,
            ),
        ] {
            let class = match id {
                STATUS => "STATIC",
                WINDOWS => "LISTBOX",
                GRID_SCROLL => "SCROLLBAR",
                _ => "BUTTON",
            };
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD
                    // The row action overlaps the list: neither sibling may paint over the other.
                    | WS_CLIPSIBLINGS
                    | WS_VISIBLE
                    | if id == STATUS || id == GRID_SCROLL {
                        style
                    } else {
                        style | WS_TABSTOP
                    },
                0,
                0,
                0,
                0,
                handle,
                id as HMENU,
                instance,
                null(),
            );
            if child.is_null() {
                DestroyWindow(handle);
                return Err(platform::err("Create overview control"));
            }
        }
        if SetWindowSubclass(
            GetDlgItem(handle, WINDOWS as i32),
            Some(list_procedure),
            WINDOWS,
            handle as usize,
        ) == 0
        {
            DestroyWindow(handle);
            return Err(platform::err("Bind overview list clicks"));
        }
        SetWindowSubclass(
            GetDlgItem(handle, ROW_REMOVE as i32),
            Some(removal_hint_proc),
            1,
            handle as usize,
        );
        let result = Self { handle, state };
        result.state.borrow().visuals.clear_foreground();
        result.state.borrow_mut().visuals.attach(handle);
        result.state.borrow_mut().underlay = Some(crate::blur_peer::Window::new(owner)?);
        result.state.borrow_mut().dpi = 0;
        result.state.borrow_mut().layout(handle);
        Ok(result)
    }
    pub fn list_visible(&self) -> bool {
        self.state.borrow().list_visible
    }
    pub unsafe fn set_list_visible(&self, value: bool) {
        let mut s = self.state.borrow_mut();
        s.list_visible = value;
        s.layout(self.handle);
    }
    pub fn take_actions(&self) -> Vec<spatial_model::Request> {
        self.state
            .try_borrow_mut()
            .map(|mut s| std::mem::take(&mut s.actions))
            .unwrap_or_default()
    }
    pub fn key(&self) -> String {
        self.state.borrow().key.clone()
    }
    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.handle) != 0
    }
    pub unsafe fn set_size_percent(&self, percent: u16) {
        self.state.borrow_mut().size_percent = percent.clamp(50, 200);
    }
    pub unsafe fn show(
        &self,
        key: String,
        name: String,
        members: Vec<Member>,
        monitors: Vec<Rect>,
        backend: Backend,
        anchor: Rect,
    ) -> Result<(), String> {
        self.place(anchor)?;
        {
            let mut s = self.state.borrow_mut();
            s.key = key;
            s.name = name;
            s.spread = false;
            s.spread_offset = 0;
            s.spread_wheel = 0;
            s.detail.clear();
            s.spread_layout = None;
            s.visible = true;
            s.hover = None;
            s.list_action_target = None;
            s.top = None;
            s.menu_open = false;
            SetWindowTextW(
                self.handle,
                wide(&format!("{} — window overview", s.name)).as_ptr(),
            );
            SetWindowTextW(
                GetDlgItem(self.handle, SPREAD as i32),
                wide("Spread windows").as_ptr(),
            );
            s.update(self.handle, members, monitors, backend);
        }
        ShowWindow(
            self.handle,
            if IsIconic(self.handle) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        if let Some(peer) = self.state.borrow().underlay.as_ref() {
            crate::blur_peer::place(peer.handle, self.handle, true);
        }
        SetForegroundWindow(self.handle);
        let focus = if self.state.borrow().list_visible {
            WINDOWS
        } else {
            ONLY
        };
        SetFocus(GetDlgItem(self.handle, focus as i32));
        Ok(())
    }
    pub unsafe fn update(
        &self,
        members: Vec<Member>,
        monitors: Vec<Rect>,
        backend: Backend,
        anchor: Rect,
    ) {
        if self.place(anchor).is_err() {
            self.hide();
            return;
        }
        if let Ok(mut s) = self.state.try_borrow_mut() {
            s.update(self.handle, members, monitors, backend);
        }
    }
    unsafe fn place(&self, anchor: Rect) -> Result<(), String> {
        let owner = self.state.borrow().owner;
        let r = RECT {
            left: anchor[0],
            top: anchor[1],
            right: anchor[2],
            bottom: anchor[3],
        };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return Err(platform::err("Read flyout monitor"));
        }
        let scale = GetDpiForWindow(owner).max(96) as f64 / 96.;
        let bounds = spatial_model::flyout_bounds(
            anchor,
            [
                info.rcWork.left,
                info.rcWork.top,
                info.rcWork.right,
                info.rcWork.bottom,
            ],
            crate::preview_size::preferred(
                crate::preview_size::Kind::Flyout,
                self.state.borrow().size_percent,
                GetDpiForWindow(owner),
            ),
            (8. * scale).round() as i32,
        );
        let mut current = RECT::default();
        GetWindowRect(self.handle, &mut current);
        if [current.left, current.top, current.right, current.bottom] != bounds
            && SetWindowPos(
                self.handle,
                HWND_TOPMOST,
                bounds[0],
                bounds[1],
                bounds[2] - bounds[0],
                bounds[3] - bounds[1],
                SWP_NOACTIVATE,
            ) == 0
        {
            return Err(platform::err("Position app flyout"));
        }
        if let Some(peer) = self.state.borrow().underlay.as_ref() {
            crate::blur_peer::place(peer.handle, self.handle, self.visible());
        }
        Ok(())
    }
    pub unsafe fn hide(&self) {
        hide(self.handle, &self.state);
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            self.state.borrow_mut().underlay.take();
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
            if !self.state.borrow().font.is_null() {
                DeleteObject(self.state.borrow().font);
            }
        }
    }
}
impl State {
    unsafe fn title_hint(&mut self, target: Option<(u64, u64)>, surface: HWND) {
        self.title_target = target;
        self.title_surface = surface;
        if let Some(e) = self
            .entries
            .iter()
            .find(|e| Some((e.data.handle, e.data.token)) == target)
        {
            self.title_tip
                .show(GetAncestor(surface, GA_ROOT), &e.data.title);
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: surface,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tracking);
        } else {
            self.title_target = None;
            self.title_tip.hide();
        }
    }
    unsafe fn clear_title_hint(&mut self) {
        self.title_target = None;
        self.title_tip.hide();
    }

    fn px(&self, v: i32) -> i32 {
        (v as f64 * self.dpi.max(96) as f64 / 96.).round() as i32
    }
    fn toolbar_offset(&self) -> i32 {
        if crate::custom_groups::id(&self.key).is_some() {
            38
        } else {
            0
        }
    }
    unsafe fn canvas(&self, h: HWND) -> Rect {
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        [
            self.px(10),
            self.px((if r.right < self.px(560) { 88 } else { 52 }) + self.toolbar_offset()),
            if !self.spread && self.list_visible && r.right >= self.px(700) {
                r.right - self.px(270)
            } else {
                r.right - self.px(10)
            },
            r.bottom
                - self.px(
                    if self.spread || !self.list_visible || r.right >= self.px(700) {
                        90
                    } else {
                        210
                    },
                ),
        ]
    }
    unsafe fn update(
        &mut self,
        h: HWND,
        mut members: Vec<Member>,
        monitors: Vec<Rect>,
        backend: Backend,
    ) {
        members.sort_by_key(|m| (m.available(), m.focused));
        let mut old = std::mem::take(&mut self.entries);
        let changed_backend = self.backend != backend;
        if changed_backend
            || members.iter().any(|m| {
                !old.iter().any(|e| {
                    e.data.handle == m.handle && e.data.token == m.token && e.data.ready == m.ready
                })
            })
        {
            self.top = None;
        }
        self.backend = backend;
        self.monitors = monitors;
        self.entries = members
            .into_iter()
            .map(|data| {
                let previous = old
                    .iter()
                    .position(|e| e.data.handle == data.handle && e.data.token == data.token)
                    .map(|i| old.remove(i));
                let renderer = if changed_backend {
                    None
                } else {
                    previous.and_then(|e| e.renderer)
                };
                let renderer = if !data.ready {
                    None
                } else {
                    renderer.or_else(|| {
                        if self.visible {
                            Renderer::create(backend, h, platform::hwnd(data.handle)).ok()
                        } else {
                            None
                        }
                    })
                };
                Entry { data, renderer }
            })
            .collect();
        if self
            .selected
            .is_none_or(|selected| !self.entries.iter().any(|e| e.data.handle == selected))
        {
            self.selected = self
                .entries
                .iter()
                .rev()
                .find(|e| e.data.focused)
                .or(self.entries.first())
                .map(|e| e.data.handle);
        }
        if self.hover.is_some_and(|hover| {
            !self
                .entries
                .iter()
                .any(|e| e.data.handle == hover && e.data.available())
        }) {
            self.hover = None;
        }
        let top = self.hover.or_else(|| {
            self.entries
                .iter()
                .rev()
                .find(|e| e.data.focused)
                .map(|e| e.data.handle)
        });
        if let Some(top) = top {
            self.raise_preview(h, top);
        }
        self.layout(h);
    }
    unsafe fn raise_preview(&mut self, h: HWND, handle: u64) {
        if self.spread
            || !self
                .entries
                .iter()
                .any(|e| e.data.handle == handle && e.data.available())
        {
            return;
        }
        if let Some(i) = self.entries.iter().position(|e| e.data.handle == handle) {
            let mut entry = self.entries.remove(i);
            if self.top != Some(handle)
                && self.backend == Backend::Dwm
                && self.visible
                && entry.data.ready
            {
                if let Ok(renderer) = Renderer::create(self.backend, h, platform::hwnd(handle)) {
                    entry.renderer = Some(renderer);
                }
            }
            self.entries.push(entry);
            self.top = Some(handle);
        }
    }
    unsafe fn layout(&mut self, h: HWND) {
        let dpi = GetDpiForWindow(h).max(96);
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        if dpi != self.dpi || self.font.is_null() {
            if self.dpi != 0 {
                self.spread_offset =
                    (self.spread_offset as f64 * dpi as f64 / self.dpi as f64).round() as i32;
            }
            self.dpi = dpi;
            let font = CreateFontW(
                -self.px(14),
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
                SPREAD,
                OPEN,
                ONLY,
                LIST_TOGGLE,
                STATUS,
                WINDOWS,
                GROUP_OPTIONS,
                EDIT_MEMBERS,
                ROW_REMOVE,
            ] {
                SendMessageW(GetDlgItem(h, id as i32), WM_SETFONT, font as usize, 1);
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            self.font = font;
        }
        if r.right < self.px(560) {
            let width = ((r.right - self.px(26)) / 2).max(20);
            for (id, x, y) in [
                (SPREAD, self.px(10), 10),
                (LIST_TOGGLE, self.px(16) + width, 10),
                (ONLY, self.px(10), 48),
                (OPEN, self.px(16) + width, 48),
            ] {
                MoveWindow(
                    GetDlgItem(h, id as i32),
                    x,
                    self.px(y + self.toolbar_offset()),
                    width,
                    self.px(28),
                    1,
                );
            }
            SetWindowTextW(
                GetDlgItem(h, SPREAD as i32),
                wide(if self.spread { "Layout" } else { "Spread" }).as_ptr(),
            );
            SetWindowTextW(GetDlgItem(h, ONLY as i32), wide("Open only").as_ptr());
        } else {
            for (id, x, width) in [(ONLY, 10, 190), (OPEN, 206, 96), (SPREAD, 308, 124)] {
                MoveWindow(
                    GetDlgItem(h, id as i32),
                    self.px(x),
                    self.px(10 + self.toolbar_offset()),
                    self.px(width),
                    self.px(28),
                    1,
                );
            }
            MoveWindow(
                GetDlgItem(h, LIST_TOGGLE as i32),
                r.right - self.px(120),
                self.px(10 + self.toolbar_offset()),
                self.px(110),
                self.px(28),
                1,
            );
            SetWindowTextW(
                GetDlgItem(h, SPREAD as i32),
                wide(if self.spread {
                    "Actual layout"
                } else {
                    "Spread windows"
                })
                .as_ptr(),
            );
            SetWindowTextW(
                GetDlgItem(h, ONLY as i32),
                wide("Open only this window").as_ptr(),
            );
        }
        SetWindowTextW(
            GetDlgItem(h, OPEN as i32),
            wide(if crate::custom_groups::id(&self.key).is_some() {
                "Open group"
            } else {
                "Open app"
            })
            .as_ptr(),
        );
        MoveWindow(
            GetDlgItem(h, STATUS as i32),
            self.px(10),
            r.bottom - self.px(78),
            (r.right - self.px(20)).max(20),
            self.px(70),
            1,
        );
        let custom = crate::custom_groups::id(&self.key).is_some();
        ShowWindow(
            GetDlgItem(h, GROUP_OPTIONS as i32),
            if custom { SW_SHOWNA } else { SW_HIDE },
        );
        MoveWindow(
            GetDlgItem(h, GROUP_OPTIONS as i32),
            r.right - self.px(142),
            self.px(10),
            self.px(132),
            self.px(30),
            1,
        );
        ShowWindow(
            GetDlgItem(h, EDIT_MEMBERS as i32),
            if custom { SW_SHOWNA } else { SW_HIDE },
        );
        MoveWindow(
            GetDlgItem(h, EDIT_MEMBERS as i32),
            r.right - self.px(280),
            self.px(10),
            self.px(132),
            self.px(30),
            1,
        );
        let canvas = self.canvas(h);
        let wide_layout = r.right >= self.px(700);
        MoveWindow(
            GetDlgItem(h, WINDOWS as i32),
            if wide_layout {
                r.right - self.px(260)
            } else {
                self.px(10)
            },
            if wide_layout {
                canvas[1]
            } else {
                r.bottom - self.px(200)
            },
            if wide_layout {
                self.px(250)
            } else {
                (r.right - self.px(20)).max(20)
            },
            if wide_layout {
                (canvas[3] - canvas[1]).max(20)
            } else {
                self.px(110)
            },
            1,
        );
        let mut rows = self
            .entries
            .iter()
            .map(|e| (e.data.handle, e.data.token, e.data.title.clone()))
            .collect::<Vec<_>>();
        rows.sort_by_key(|r| r.1);
        let list = GetDlgItem(h, WINDOWS as i32);
        if custom {
            SetPropW(
                list,
                windows_sys::core::w!("StageManager.MembershipActions"),
                1usize as HANDLE,
            );
        } else {
            RemovePropW(
                list,
                windows_sys::core::w!("StageManager.MembershipActions"),
            );
        }
        SendMessageW(list, LB_SETITEMHEIGHT, 0, self.px(30) as isize);
        if rows != self.list_members || SendMessageW(list, LB_GETCOUNT, 0, 0) != rows.len() as isize
        {
            let scroll = SendMessageW(list, LB_GETTOPINDEX, 0, 0);
            SendMessageW(list, WM_SETREDRAW, 0, 0);
            SendMessageW(list, LB_RESETCONTENT, 0, 0);
            for (_, token, title) in &rows {
                let index = SendMessageW(list, LB_ADDSTRING, 0, wide(title).as_ptr() as isize);
                if index >= 0 {
                    SendMessageW(list, LB_SETITEMDATA, index as usize, *token as isize);
                }
            }
            SendMessageW(list, LB_SETTOPINDEX, scroll.max(0) as usize, 0);
            SendMessageW(list, WM_SETREDRAW, 1, 0);
            InvalidateRect(list, null(), 1);
            self.list_members = rows;
        }
        let selected_row = self
            .list_members
            .iter()
            .position(|r| Some(r.0) == self.selected);
        let row = selected_row.map_or(-1, |i| i as isize);
        // Preserve independent list scrolling during periodic preview updates.
        if SendMessageW(list, LB_GETCURSEL, 0, 0) != row {
            SendMessageW(list, LB_SETCURSEL, row as usize, 0);
        }
        // WM_SETREDRAW(TRUE) can restore WS_VISIBLE; reapply collapse after data updates.
        let wants_visible = self.list_visible && !self.spread;
        ShowWindow(
            GetDlgItem(h, LIST_TOGGLE as i32),
            if self.spread { SW_HIDE } else { SW_SHOWNA },
        );
        let is_visible = GetWindowLongPtrW(list, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        if wants_visible != is_visible {
            ShowWindow(list, if wants_visible { SW_SHOWNA } else { SW_HIDE });
        }
        SetWindowTextW(
            GetDlgItem(h, LIST_TOGGLE as i32),
            wide(if wants_visible {
                "Hide list"
            } else {
                "Show list"
            })
            .as_ptr(),
        );
        let members = self
            .entries
            .iter()
            .map(|e| e.data.clone())
            .collect::<Vec<_>>();
        let canvas = self.canvas(h);
        if self.spread {
            self.layout_spread(h, &members, canvas);
        } else {
            self.detail.clear();
            self.spread_layout = None;
            ShowWindow(GetDlgItem(h, GRID_SCROLL as i32), SW_HIDE);
            self.scene = spatial_model::arrange(&self.monitors, &members, canvas, self.spread);
            for e in &self.entries {
                if let Some(renderer) = &e.renderer {
                    let a = self
                        .scene
                        .windows
                        .iter()
                        .find(|(id, _)| *id == e.data.handle)
                        .map(|(_, r)| [r[0] + 3, r[1] + 3, r[2] - 3, r[3] - 3])
                        .unwrap_or([0; 4]);
                    renderer.layout(a, if self.visible { canvas } else { [0; 4] });
                }
            }
        }
        self.layout_remove(h);
        if let Some(target) = self.title_target {
            self.title_hint(Some(target), self.title_surface);
        }
        EnableWindow(GetDlgItem(h, OPEN as i32), self.selected.is_some().into());
        EnableWindow(
            GetDlgItem(h, ONLY as i32),
            self.entries
                .iter()
                .any(|e| Some(e.data.handle) == self.selected && e.data.available())
                .into(),
        );
        let title = self
            .entries
            .iter()
            .find(|e| Some(e.data.handle) == self.selected)
            .map(|e| e.data.title.as_str())
            .unwrap_or("No managed windows in this app");
        let help = if self.spread {
            "Scroll to browse. Hover or arrows select; click/Enter opens only."
        } else if crate::custom_groups::id(&self.key).is_some() {
            "Remove: this group only. Stop managing: restore and untrack. Close: ask the app to close."
        } else {
            "Click a name or preview to open only. Open app restores all."
        };
        SetWindowTextW(
            GetDlgItem(h, STATUS as i32),
            wide(&format!("{title}\n{} — selected window\n{help}", self.name)).as_ptr(),
        );
        if self.backend == Backend::Wgc && self.visible {
            SetTimer(h, 1, 100, None);
        } else {
            KillTimer(h, 1);
        }
        InvalidateRect(h, null(), 0);
    }
    unsafe fn layout_remove(&mut self, h: HWND) {
        self.layout_primary_remove(h);
        self.layout_replacements(h);
        let list = GetDlgItem(h, WINDOWS as i32);
        let mut client = RECT::default();
        GetClientRect(list, &mut client);
        let mut used = 0;
        if crate::custom_groups::id(&self.key).is_some() && self.list_visible && !self.spread {
            for (index, member) in self.list_members.iter().enumerate() {
                let target = (member.0, member.1);
                if Some(target) == self.remove_target {
                    continue;
                }
                let mut row = RECT::default();
                if SendMessageW(list, LB_GETITEMRECT, index, &mut row as *mut _ as isize)
                    == LB_ERR as isize
                    || row.top < 0
                    || row.bottom > client.bottom
                {
                    continue;
                }
                if used == self.row_removals.len() {
                    let button = CreateWindowExW(
                        0,
                        wide("BUTTON").as_ptr(),
                        wide("Remove").as_ptr(),
                        WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | BS_OWNERDRAW as u32,
                        0,
                        0,
                        0,
                        0,
                        h,
                        (EXTRA_ROW_REMOVE + used) as HMENU,
                        GetModuleHandleW(null()),
                        null(),
                    );
                    if button.is_null() {
                        break;
                    }
                    SetWindowSubclass(button, Some(removal_hint_proc), 1, h as usize);
                    self.row_removals.push((button, None));
                }
                let button = self.row_removals[used].0;
                self.row_removals[used].1 = Some(target);
                let rule = self
                    .entries
                    .iter()
                    .any(|e| e.data.handle == target.0 && e.data.app_rule.is_some());
                SetWindowTextW(button, wide(if rule { "App ×" } else { "Remove" }).as_ptr());
                SendMessageW(button, WM_SETFONT, self.font as usize, 0);
                let mut at = POINT {
                    x: client.right - self.px(70),
                    y: row.top + self.px(2),
                };
                MapWindowPoints(list, h, &mut at, 1);
                SetWindowPos(
                    button,
                    HWND_TOP,
                    at.x,
                    at.y,
                    self.px(66),
                    self.px(26),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                used += 1;
            }
        }
        for (button, target) in &mut self.row_removals[used..] {
            *target = None;
            ShowWindow(*button, SW_HIDE);
        }
        if self.remove_target.is_some() {
            SetWindowPos(
                GetDlgItem(h, ROW_REMOVE as i32),
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }
    unsafe fn layout_replacements(&mut self, h: HWND) {
        let list = GetDlgItem(h, WINDOWS as i32);
        let mut client = RECT::default();
        GetClientRect(list, &mut client);
        let mut used = 0;
        if crate::custom_groups::id(&self.key).is_some() && self.list_visible && !self.spread {
            for (index, member) in self.list_members.iter().enumerate().filter(|(_, m)| {
                self.entries
                    .iter()
                    .any(|e| e.data.handle == m.0 && e.data.closed)
            }) {
                let mut row = RECT::default();
                if SendMessageW(list, LB_GETITEMRECT, index, &mut row as *mut _ as isize)
                    == LB_ERR as isize
                    || row.top < 0
                    || row.bottom > client.bottom
                {
                    continue;
                }
                if used == self.row_replacements.len() {
                    let button = CreateWindowExW(
                        0,
                        wide("BUTTON").as_ptr(),
                        wide("Replace…").as_ptr(),
                        WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | BS_OWNERDRAW as u32,
                        0,
                        0,
                        0,
                        0,
                        h,
                        (ROW_REPLACE + used) as HMENU,
                        GetModuleHandleW(null()),
                        null(),
                    );
                    if button.is_null() {
                        break;
                    }
                    self.row_replacements.push((button, None));
                }
                let button = self.row_replacements[used].0;
                self.row_replacements[used].1 = Some((member.0, member.1));
                SendMessageW(button, WM_SETFONT, self.font as usize, 0);
                let mut at = POINT {
                    x: client.right - self.px(146),
                    y: row.top + self.px(2),
                };
                MapWindowPoints(list, h, &mut at, 1);
                SetWindowPos(
                    button,
                    HWND_TOP,
                    at.x,
                    at.y,
                    self.px(72),
                    self.px(26),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                used += 1;
            }
        }
        for (button, target) in &mut self.row_replacements[used..] {
            *target = None;
            ShowWindow(*button, SW_HIDE);
        }
    }
    unsafe fn layout_primary_remove(&mut self, h: HWND) {
        let button = GetDlgItem(h, ROW_REMOVE as i32);
        self.remove_target = None;
        if crate::custom_groups::id(&self.key).is_some() && self.list_visible && !self.spread {
            let action = self.list_action_target.filter(|target| {
                self.list_members
                    .iter()
                    .any(|row| (row.0, row.1) == *target)
            });
            if let Some(index) = self.list_members.iter().position(|row| {
                action.is_some_and(|target| (row.0, row.1) == target)
                    || (action.is_none() && Some(row.0) == self.selected)
            }) {
                let list = GetDlgItem(h, WINDOWS as i32);
                let mut row = RECT::default();
                let mut client = RECT::default();
                GetClientRect(list, &mut client);
                if SendMessageW(list, LB_GETITEMRECT, index, &mut row as *mut _ as isize)
                    != LB_ERR as isize
                    && row.top >= 0
                    && row.bottom <= client.bottom
                {
                    let mut at = POINT {
                        x: client.right - self.px(70),
                        y: row.top + self.px(2),
                    };
                    MapWindowPoints(list, h, &mut at, 1);
                    let target = &self.list_members[index];
                    self.remove_target = Some((target.0, target.1));
                    let rule = self
                        .entries
                        .iter()
                        .any(|e| e.data.handle == target.0 && e.data.app_rule.is_some());
                    SetWindowTextW(button, wide(if rule { "App ×" } else { "Remove" }).as_ptr());
                    SetWindowPos(
                        button,
                        HWND_TOP,
                        at.x,
                        at.y,
                        self.px(66),
                        self.px(26),
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                    return;
                }
            }
        }
        ShowWindow(button, SW_HIDE);
    }
    unsafe fn paint(&self, h: HWND) {
        let paint = self.visuals.begin();
        let dc = paint.dc;
        let mut client = RECT::default();
        GetClientRect(h, &mut client);
        // One contained backing gives the flyout its own visual boundary, independent of focus.
        paint.whole_backing(client, self.visuals.panel());
        let footer = RECT {
            left: self.px(6),
            top: client.bottom - self.px(84),
            right: client.right - self.px(6),
            bottom: client.bottom - self.px(4),
        };
        paint.backing(footer, self.visuals.panel());
        // Light glass padding; child controls paint their own text alpha.
        for id in [
            SPREAD,
            OPEN,
            ONLY,
            LIST_TOGGLE,
            STATUS,
            WINDOWS,
            GROUP_OPTIONS,
            EDIT_MEMBERS,
            ROW_REMOVE,
        ] {
            if IsWindowVisible(GetDlgItem(h, id as i32)) == 0
                || (id == WINDOWS && (!self.list_visible || self.spread))
                || (id == LIST_TOGGLE && self.spread)
            {
                continue;
            }
            let mut r = RECT::default();
            GetWindowRect(GetDlgItem(h, id as i32), &mut r);
            let mut origin = POINT { x: 0, y: 0 };
            ClientToScreen(h, &mut origin);
            OffsetRect(&mut r, -origin.x, -origin.y);
            InflateRect(&mut r, self.px(2), self.px(2));
            if id == WINDOWS {
                r.bottom = r
                    .bottom
                    .min(r.top + self.px(self.list_members.len() as i32 * 30 + 4));
            }
            paint.backing(r, self.visuals.panel());
        }
        SetTextColor(dc, self.visuals.text());
        SelectObject(dc, self.font);
        SetBkMode(dc, TRANSPARENT as i32);
        if self.spread {
            self.paint_spread(&paint);
            paint.finish();
            return;
        }
        let canvas = self.canvas(h);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, canvas[0], canvas[1], canvas[2], canvas[3]);
        for (i, a) in self.scene.monitors.iter().enumerate() {
            let r = RECT {
                left: a[0],
                top: a[1],
                right: a[2],
                bottom: a[3],
            };
            paint.surface(r, self.visuals.panel());
            paint.frame(r, self.visuals.border());
            let text = format!("Display {}", i + 1);
            let label = RECT {
                left: a[0] + 4,
                top: a[1] + 4,
                right: a[2] - 4,
                bottom: a[1] + self.px(22),
            };
            paint.text(
                &text,
                label,
                DT_SINGLELINE | DT_NOPREFIX,
                self.visuals.text(),
            );
        }
        for (id, a) in &self.scene.windows {
            let unavailable = self
                .entries
                .iter()
                .any(|e| e.data.handle == *id && !e.data.available());
            let focused = !unavailable && (Some(*id) == self.hover || Some(*id) == self.selected);
            let r = RECT {
                left: a[0],
                top: a[1],
                right: a[2],
                bottom: a[3],
            };
            paint.opaque(r, self.visuals.panel());
            FrameRect(
                dc,
                &r,
                if focused {
                    self.visuals.accent()
                } else {
                    self.visuals.border()
                },
            );
            if unavailable {
                let label = self
                    .entries
                    .iter()
                    .find(|e| e.data.handle == *id)
                    .map(|e| e.data.title.as_str())
                    .unwrap_or("Application closed");
                paint.placeholder(r, label);
                continue;
            }
            if focused {
                let r = RECT {
                    left: a[0] + 1,
                    top: a[1] + 1,
                    right: a[2] - 1,
                    bottom: a[3] - 1,
                };
                FrameRect(dc, &r, self.visuals.accent());
            }
            if let Some(renderer) = self
                .entries
                .iter()
                .find(|e| e.data.handle == *id)
                .and_then(|e| e.renderer.as_ref())
            {
                renderer.paint(dc, [a[0] + 3, a[1] + 3, a[2] - 3, a[3] - 3]);
            }
        }
        RestoreDC(dc, saved);
        paint.finish();
        if self.list_visible && !self.spread {
            RedrawWindow(
                GetDlgItem(h, WINDOWS as i32),
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_UPDATENOW,
            );
        }
    }
}
unsafe fn hide(h: HWND, state: &RefCell<State>) {
    if let Ok(mut s) = state.try_borrow_mut() {
        if let Some(peer) = s.underlay.as_ref() {
            ShowWindow(peer.handle, SW_HIDE);
        }
        s.clear_title_hint();
        s.visible = false;
        s.list_press = None;
        s.list_action_target = None;
        s.remove_target = None;
        s.detail.clear();
        for e in &mut s.entries {
            e.renderer = None;
        }
        KillTimer(h, 1);
    }
    ShowWindow(h, SW_HIDE);
}
unsafe fn send(h: HWND, state: &RefCell<State>, action: usize, handle: u64, token: u64) {
    if matches!(
        action,
        OPEN_ONLY | PARK_ONE | CLOSE_ONE | ADD_TO_GROUP | EXCLUDE_APP
    ) && !state
        .borrow()
        .entries
        .iter()
        .any(|e| e.data.handle == handle && e.data.token == token && e.data.available())
    {
        return;
    }
    if action == REPLACE_CLOSED {
        let request = {
            let s = state.borrow();
            crate::custom_groups::id(&s.key)
                .filter(|_| {
                    token == 0
                        && s.entries
                            .iter()
                            .any(|e| e.data.handle == handle && e.data.closed)
                })
                .map(|id| (s.owner, id))
        };
        if let Some((owner, group)) = request {
            hide(h, state);
            PostMessageW(owner, REPLACE_GROUP_WINDOW, group as usize, handle as isize);
        }
        return;
    }
    if action == EXCLUDE_APP {
        let owner = state.borrow().owner;
        hide(h, state);
        PostMessageW(owner, EXCLUDE_APP_MESSAGE, handle as usize, token as isize);
        return;
    }
    if action == ADD_TO_GROUP {
        let owner = state.borrow().owner;
        hide(h, state);
        PostMessageW(owner, ADD_GROUP_WINDOW, handle as usize, token as isize);
        return;
    }
    let owner = {
        let mut s = state.borrow_mut();
        if s.actions.len() >= 32 {
            return;
        }
        let app_rule = s
            .entries
            .iter()
            .find(|e| e.data.handle == handle && e.data.token == token)
            .and_then(|e| e.data.app_rule.clone());
        let context = s.key.clone();
        s.actions.push(spatial_model::Request {
            context,
            app_rule,
            action,
            handle,
            token,
        });
        s.owner
    };
    if matches!(action, OPEN_APP | OPEN_ONLY) {
        hide(h, state);
    }
    PostMessageW(owner, ACTION, 0, 0);
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
    if msg == WM_ACTIVATE && w & 0xffff == WA_INACTIVE as usize {
        let dismiss = (*ptr)
            .try_borrow()
            .map(|s| s.visible && !s.menu_open)
            .unwrap_or(false);
        if dismiss {
            hide(h, &*ptr);
        }
        return 0;
    }
    if msg == WM_CLOSE
        || (msg == WM_KEYDOWN && w == 27)
        || (msg == WM_COMMAND && matches!(w & 0xffff, CLOSE | 2))
    {
        hide(h, &*ptr);
        return 0;
    }
    if msg == WM_GETDLGCODE && (*ptr).try_borrow().is_ok_and(|s| s.spread) {
        return DLGC_WANTARROWS as isize;
    }
    if msg == DM_GETDEFID {
        return (ONLY | ((DC_HASDEFID as usize) << 16)) as isize;
    }
    if msg == WM_GETMINMAXINFO {
        let dpi = GetDpiForWindow(h).max(96) as f64 / 96.;
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
        let limits = &mut *(l as *mut MINMAXINFO);
        limits.ptMinTrackSize.x = ((320. * dpi) as i32).min(info.rcWork.right - info.rcWork.left);
        limits.ptMinTrackSize.y = ((460. * dpi) as i32).min(info.rcWork.bottom - info.rcWork.top);
        return 0;
    }
    if msg == WM_DPICHANGED {
        // Geometry is owned by the tile anchor; refresh scaled controls here.
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.layout(h);
        }
        return 0;
    }
    if msg == WM_COMMAND
        && matches!(w & 0xffff, GROUP_OPTIONS | EDIT_MEMBERS)
        && (w >> 16) as u32 == BN_CLICKED
    {
        let target = {
            let s = (*ptr).borrow();
            crate::custom_groups::id(&s.key).map(|id| (s.owner, id))
        };
        if let Some((owner, id)) = target {
            hide(h, &*ptr);
            PostMessageW(
                owner,
                if w & 0xffff == EDIT_MEMBERS {
                    EDIT_GROUP_MEMBERS
                } else {
                    MANAGE_GROUP
                },
                id as usize,
                0,
            );
        }
        return 0;
    }
    if msg == WM_CONTEXTMENU {
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.clear_title_hint();
        }
        let (target, point) = {
            let Ok(s) = (*ptr).try_borrow() else {
                return 0;
            };
            if l == -1 {
                let mut r = RECT::default();
                GetWindowRect(h, &mut r);
                (
                    s.selected.and_then(|id| {
                        s.entries
                            .iter()
                            .find(|e| e.data.handle == id)
                            .map(|e| (id, e.data.token))
                    }),
                    POINT {
                        x: r.left + 40,
                        y: r.top + 60,
                    },
                )
            } else {
                let p = POINT {
                    x: (l as u16) as i16 as i32,
                    y: ((l >> 16) as u16) as i16 as i32,
                };
                let mut local = p;
                ScreenToClient(h, &mut local);
                (
                    if spatial_model::contains(s.canvas(h), local.x, local.y) {
                        s.hit_at(h, local.x, local.y).and_then(|id| {
                            s.entries
                                .iter()
                                .find(|e| e.data.handle == id)
                                .map(|e| (id, e.data.token))
                        })
                    } else if w as HWND == GetDlgItem(h, WINDOWS as i32) {
                        let list = GetDlgItem(h, WINDOWS as i32);
                        let mut at = p;
                        ScreenToClient(list, &mut at);
                        let packed = ((at.y as u16 as u32) << 16) | at.x as u16 as u32;
                        let row = SendMessageW(list, LB_ITEMFROMPOINT, 0, packed as isize) as u32;
                        if row >> 16 == 0 {
                            s.list_members
                                .get((row & 0xffff) as usize)
                                .map(|r| (r.0, r.1))
                        } else {
                            None
                        }
                    } else {
                        None
                    },
                    p,
                )
            }
        };
        if let Some((handle, token)) = target {
            let custom = crate::custom_groups::id(&(*ptr).borrow().key).is_some();
            let mut items = vec![
                crate::dialogs::Item::Action(
                    OPEN_ONLY as u32,
                    "Open only this window".into(),
                    false,
                ),
                crate::dialogs::Item::Action(
                    PARK_ONE as u32,
                    "Park this window (keep managed)".into(),
                    false,
                ),
                crate::dialogs::Item::Separator,
                crate::dialogs::Item::Action(
                    REMOVE_ONE as u32,
                    crate::window_actions::WindowAction::StopManaging
                        .label()
                        .into(),
                    false,
                ),
            ];
            items.insert(
                2,
                crate::dialogs::Item::Action(
                    ADD_TO_GROUP as u32,
                    "Add to custom group…".into(),
                    false,
                ),
            );
            items.push(crate::dialogs::Item::Action(
                EXCLUDE_APP as u32,
                "Exclude this app…".into(),
                false,
            ));
            items.push(crate::dialogs::Item::Separator);
            items.push(crate::dialogs::Item::Action(
                CLOSE_ONE as u32,
                crate::window_actions::WindowAction::CloseWindow
                    .label()
                    .into(),
                false,
            ));
            if token == 0 {
                items.clear();
                if custom
                    && (*ptr)
                        .borrow()
                        .entries
                        .iter()
                        .any(|e| e.data.handle == handle && e.data.closed)
                {
                    items.push(crate::dialogs::Item::Action(
                        REPLACE_CLOSED as u32,
                        "Replace closed window…".into(),
                        false,
                    ));
                }
            }
            if custom {
                items.insert(
                    if token == 0 { 0 } else { 3 },
                    crate::dialogs::Item::Action(
                        REMOVE_FROM_GROUP as u32,
                        if (*ptr)
                            .borrow()
                            .entries
                            .iter()
                            .any(|e| e.data.handle == handle && e.data.app_rule.is_some())
                        {
                            "Remove app from this group (keep managed)".into()
                        } else {
                            crate::window_actions::WindowAction::RemoveMembership
                                .label()
                                .into()
                        },
                        false,
                    ),
                );
            }
            if let Ok(mut s) = (*ptr).try_borrow_mut() {
                s.menu_open = true;
            }
            let result = crate::dialogs::popup(h, &items, point);
            if let Ok(mut s) = (*ptr).try_borrow_mut() {
                s.menu_open = false;
            }
            if let Ok(action) = result {
                if action != 0 {
                    send(h, &*ptr, action as usize, handle, token);
                }
            }
            let foreground = GetForegroundWindow();
            if foreground != h && IsChild(h, foreground) == 0 {
                hide(h, &*ptr);
            }
        } else {
            let s = (*ptr).borrow();
            if let Some(id) = crate::custom_groups::id(&s.key) {
                PostMessageW(s.owner, MANAGE_GROUP, id as usize, 0);
            }
        }
        return 0;
    }
    let mut action = None;
    {
        let Ok(mut s) = (*ptr).try_borrow_mut() else {
            return DefWindowProcW(h, msg, w, l);
        };
        match msg {
            WM_MOUSEWHEEL if s.spread => {
                s.clear_title_hint();
                s.spread_wheel += ((w >> 16) as u16) as i16 as i32;
                let steps = s.spread_wheel / 120;
                s.spread_wheel %= 120;
                let target = s.spread_offset - steps * s.px(100);
                s.scroll_spread(h, target);
                return 0;
            }
            WM_VSCROLL if s.spread && l as HWND == GetDlgItem(h, GRID_SCROLL as i32) => {
                s.scroll_command(h, (w & 0xffff) as i32);
                return 0;
            }
            WM_KEYDOWN if s.spread => {
                if w == 13 {
                    if let Some(e) = s.entries.iter().find(|e| Some(e.data.handle) == s.selected) {
                        action = Some((OPEN_ONLY, e.data.handle, e.data.token));
                    }
                } else if s.navigate_spread(h, w as u16) {
                    return 0;
                }
            }
            WM_SIZE => {
                s.layout(h);
                return 0;
            }
            WM_PAINT => {
                s.paint(h);
                return 0;
            }
            WM_TIMER => {
                if s.visible {
                    InvalidateRect(h, null(), 0);
                }
                return 0;
            }
            WM_MOUSELEAVE => {
                s.clear_title_hint();
                return 0;
            }
            WM_MOUSEMOVE => {
                let x = (l as u16) as i16 as i32;
                let y = ((l >> 16) as u16) as i16 as i32;
                let hint = s.hit_at(h, x, y).and_then(|handle| {
                    s.entries
                        .iter()
                        .find(|e| e.data.handle == handle)
                        .map(|e| (handle, e.data.token))
                });
                s.title_hint(hint, h);
                let hovered = if spatial_model::contains(s.canvas(h), x, y) {
                    s.hit_at(h, x, y).filter(|id| {
                        s.entries
                            .iter()
                            .any(|e| e.data.handle == *id && e.data.available())
                    })
                } else {
                    None
                };
                if s.hover != hovered {
                    s.hover = hovered;
                    if let Some(id) = hovered {
                        s.selected = Some(id);
                        s.raise_preview(h, id);
                    }
                    s.layout(h);
                }
                return 0;
            }
            WM_LBUTTONUP => {
                let x = (l as u16) as i16 as i32;
                let y = ((l >> 16) as u16) as i16 as i32;
                if spatial_model::contains(s.canvas(h), x, y) {
                    if let Some(id) = s.hit_at(h, x, y).filter(|id| {
                        s.entries
                            .iter()
                            .any(|e| e.data.handle == *id && e.data.available())
                    }) {
                        if let Some(e) = s.entries.iter().find(|e| e.data.handle == id) {
                            action = Some((OPEN_ONLY, id, e.data.token));
                        }
                    }
                }
            }
            WM_COMMAND => match w & 0xffff {
                id if id >= ROW_REPLACE && id - ROW_REPLACE < s.row_replacements.len() => {
                    if (w >> 16) as u32 == BN_CLICKED {
                        if let Some((handle, token)) = s.row_replacements[id - ROW_REPLACE].1 {
                            action = Some((REPLACE_CLOSED, handle, token));
                        }
                    }
                }
                id if id >= EXTRA_ROW_REMOVE && id - EXTRA_ROW_REMOVE < s.row_removals.len() => {
                    if (w >> 16) as u32 == BN_CLICKED {
                        if let Some((handle, token)) = s.row_removals[id - EXTRA_ROW_REMOVE].1 {
                            action = Some((REMOVE_FROM_GROUP, handle, token));
                        }
                    }
                }
                ROW_REMOVE => {
                    if (w >> 16) as u32 == BN_CLICKED {
                        if let Some((handle, token)) = s.remove_target {
                            action = Some((REMOVE_FROM_GROUP, handle, token));
                        }
                    }
                }
                WINDOWS => {
                    let notification = (w >> 16) as u32;
                    if notification == LBN_SELCHANGE {
                        let row = SendMessageW(GetDlgItem(h, WINDOWS as i32), LB_GETCURSEL, 0, 0);
                        if row >= 0 {
                            if let Some((id, token, _)) = s.list_members.get(row as usize).cloned()
                            {
                                s.list_action_target = Some((id, token));
                                s.selected = Some(id);
                                s.hover = s
                                    .entries
                                    .iter()
                                    .any(|e| e.data.handle == id && e.data.available())
                                    .then_some(id);
                                s.raise_preview(h, id);
                                s.layout(h);
                            }
                        }
                    }
                    return 0;
                }
                1 => {
                    if let Some(e) = s.entries.iter().find(|e| Some(e.data.handle) == s.selected) {
                        action = Some((OPEN_ONLY, e.data.handle, e.data.token));
                    }
                }
                LIST_TOGGLE => {
                    if (w >> 16) as u32 == BN_CLICKED {
                        s.list_action_target = None;
                        s.list_visible = !s.list_visible;
                        PostMessageW(s.owner, PREFS_CHANGED, 0, 0);
                        s.list_press = None;
                        let list = GetDlgItem(h, WINDOWS as i32);
                        if !s.list_visible && GetFocus() == list {
                            SetFocus(GetDlgItem(h, LIST_TOGGLE as i32));
                        }
                        s.layout(h);
                        if s.list_visible {
                            SetFocus(list);
                        }
                    }
                    return 0;
                }
                SPREAD => {
                    s.list_action_target = None;
                    s.spread = !s.spread;
                    s.spread_offset = 0;
                    s.spread_wheel = 0;
                    s.top = None;
                    SetWindowTextW(
                        GetDlgItem(h, SPREAD as i32),
                        wide(if s.spread {
                            "Actual layout"
                        } else {
                            "Spread windows"
                        })
                        .as_ptr(),
                    );
                    s.layout(h);
                    if s.spread {
                        if let Some(grid) = &s.spread_layout {
                            if let Some(id) = s.selected {
                                let offset = grid.reveal(id);
                                s.scroll_spread(h, offset);
                            }
                        }
                        SetFocus(h);
                    } else if let Some(id) = s.selected {
                        s.raise_preview(h, id);
                        s.layout(h);
                    }
                    return 0;
                }
                OPEN | ONLY => {
                    if let Some(id) = s.selected {
                        if let Some(e) = s.entries.iter().find(|e| e.data.handle == id) {
                            action = Some((
                                if w & 0xffff == ONLY {
                                    OPEN_ONLY
                                } else {
                                    OPEN_APP
                                },
                                id,
                                e.data.token,
                            ));
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    if let Some((kind, id, token)) = action {
        send(h, &*ptr, kind, id, token);
        return 0;
    }
    DefWindowProcW(h, msg, w, l)
}

/// Dismiss same-thread outside clicks even if the target does not take activation.
/// Other applications dismiss through WM_ACTIVATE. Native member menus are exempt.
pub unsafe fn dismiss_outside(h: HWND, message: &MSG) {
    if h.is_null()
        || !matches!(
            message.message,
            WM_LBUTTONDOWN
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_XBUTTONDOWN
                | WM_NCLBUTTONDOWN
                | WM_NCRBUTTONDOWN
                | WM_NCMBUTTONDOWN
                | WM_NCXBUTTONDOWN
        )
    {
        return;
    }
    if message.hwnd == h || IsChild(h, message.hwnd) != 0 {
        return;
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if !ptr.is_null() {
        let dismiss = (*ptr)
            .try_borrow()
            .map(|s| s.visible && !s.menu_open)
            .unwrap_or(false);
        if dismiss {
            hide(h, &*ptr);
        }
    }
}

/// Find an actual row, excluding empty client space and scroll bars.
unsafe fn list_target_at(list: HWND, parent: HWND, l: LPARAM) -> Option<(u64, u64)> {
    let x = (l as u16) as i16 as i32;
    let y = ((l >> 16) as u16) as i16 as i32;
    let hit = SendMessageW(list, LB_ITEMFROMPOINT, 0, l) as u32;
    if hit >> 16 != 0 {
        return None;
    }
    let row = (hit & 0xffff) as usize;
    let mut rect = RECT::default();
    if SendMessageW(list, LB_GETITEMRECT, row, &mut rect as *mut _ as isize) == LB_ERR as isize
        || x < rect.left
        || x >= rect.right
        || y < rect.top
        || y >= rect.bottom
    {
        return None;
    }
    let ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return None;
    }
    let s = (*ptr).try_borrow().ok()?;
    if !s.list_visible {
        return None;
    }
    s.list_members.get(row).map(|r| (r.0, r.1))
}
unsafe fn hover_list_row(parent: HWND, list: HWND, target: Option<(u64, u64)>) {
    let Some((handle, token)) = target else {
        return;
    };
    let ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return;
    }
    if let Ok(mut s) = (*ptr).try_borrow_mut() {
        if s.list_visible
            && s.entries
                .iter()
                .any(|e| e.data.handle == handle && e.data.token == token)
            && s.list_action_target != Some((handle, token))
        {
            s.list_action_target = Some((handle, token));
            s.layout_remove(parent);
        }
        if token == 0 {
            return;
        }
        if s.list_visible
            && s.entries
                .iter()
                .any(|e| e.data.handle == handle && e.data.token == token)
            && (s.selected != Some(handle) || s.hover != Some(handle))
        {
            s.selected = Some(handle);
            s.hover = Some(handle);
            s.raise_preview(parent, handle);
            // Programmatic selection does not confirm/open or move keyboard focus.
            SendMessageW(
                list,
                LB_SETCURSEL,
                s.list_members
                    .iter()
                    .position(|r| r.0 == handle && r.1 == token)
                    .unwrap_or(usize::MAX),
                0,
            );
            s.layout(parent);
        }
    }
}
unsafe extern "system" fn removal_hint_proc(
    button: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    parent: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(button, Some(removal_hint_proc), id);
        return DefSubclassProc(button, msg, w, l);
    }
    let parent = parent as HWND;
    let ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const RefCell<State>;
    if !ptr.is_null() {
        if msg == WM_MOUSEMOVE {
            if let Ok(mut s) = (*ptr).try_borrow_mut() {
                s.title_target = None;
                s.title_tip.show(
                    parent,
                    &format!("{} App × removes the whole all-windows app rule; use Edit members to choose specific windows.",crate::window_actions::WindowAction::RemoveMembership.description()),
                );
                let mut event = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: button,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut event);
            }
        } else if msg == WM_MOUSELEAVE || msg == WM_LBUTTONDOWN {
            if let Ok(mut s) = (*ptr).try_borrow_mut() {
                s.clear_title_hint();
            }
        }
    }
    DefSubclassProc(button, msg, w, l)
}
unsafe extern "system" fn list_procedure(
    list: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    parent: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(list, Some(list_procedure), id);
        return DefSubclassProc(list, msg, w, l);
    }
    let parent = parent as HWND;
    let ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return DefSubclassProc(list, msg, w, l);
    }
    if msg == WM_MOUSELEAVE {
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.clear_title_hint();
        }
    } else if msg == WM_MOUSEMOVE {
        let target = list_target_at(list, parent, l);
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.title_hint(target, list);
        }
        hover_list_row(parent, list, target);
    } else if msg == WM_VSCROLL {
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.clear_title_hint();
        }
        let result = DefSubclassProc(list, msg, w, l);
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.layout_remove(parent);
        }
        return result;
    } else if msg == WM_MOUSEWHEEL {
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.clear_title_hint();
        }
        let result = DefSubclassProc(list, msg, w, l);
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.layout_remove(parent);
        }
        let mut point = POINT::default();
        if GetCursorPos(&mut point) != 0 && WindowFromPoint(point) == list {
            ScreenToClient(list, &mut point);
            let packed = (((point.y as u16 as u32) << 16) | point.x as u16 as u32) as isize;
            hover_list_row(parent, list, list_target_at(list, parent, packed));
        }
        return result;
    } else if msg == WM_LBUTTONDOWN {
        let target = list_target_at(list, parent, l);
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.list_press = target;
        }
    } else if matches!(msg, WM_CANCELMODE | WM_CAPTURECHANGED | WM_RBUTTONDOWN) {
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            s.list_press = None;
        }
    } else if msg == WM_LBUTTONUP {
        let release = list_target_at(list, parent, l);
        let pressed = (*ptr)
            .try_borrow_mut()
            .ok()
            .and_then(|mut s| s.list_press.take());
        let target = pressed.filter(|p| Some(*p) == release);
        // Let the list release capture and finish native selection before hiding the flyout.
        let result = DefSubclassProc(list, msg, w, l);
        if let Some((handle, token)) = target {
            send(parent, &*ptr, OPEN_ONLY, handle, token);
        }
        return result;
    }
    DefSubclassProc(list, msg, w, l)
}

#[cfg(test)]
mod list_tests {
    use super::*;
    #[test]
    fn full_title_tips_cover_live_and_closed_entries_without_changing_actions() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let list = GetDlgItem(window.handle, WINDOWS as i32);
            let mut members = fixture_members();
            members[0].ready = false;
            members[0].title = format!("Live — {}", "long title ".repeat(60));
            members[1].ready = false;
            members[1].closed = true;
            members[1].token = 0;
            members[1].title = format!("Application closed — {}", "saved title ".repeat(60));
            let mut s = window.state.borrow_mut();
            s.update(window.handle, members.clone(), vec![], Backend::Dwm);
            let selected = s.selected;
            s.title_hint(Some((1, 10)), list);
            assert_eq!(s.title_tip.text(), members[0].title);
            s.layout(window.handle);
            assert_eq!(s.title_surface, list);
            assert_eq!(s.title_tip.text(), members[0].title);
            s.title_hint(Some((2, 0)), window.handle);
            assert_eq!(s.title_tip.text(), members[1].title);
            assert_eq!(s.selected, selected);
            assert!(s.actions.is_empty());
            s.title_hint(None, list);
            assert!(!s.title_tip.active());
            s.title_hint(Some((2, 0)), list);
            drop(s);
            window.hide();
            assert!(!window.state.borrow().title_tip.active());
            assert!(window.state.borrow().title_target.is_none());
        }
    }
    fn fixture_members() -> Vec<Member> {
        vec![
            Member {
                app_rule: None,
                closed: false,
                handle: 1,
                token: 10,
                title: "One".into(),
                frame: [0, 0, 800, 600],
                focused: false,
                ready: true,
            },
            Member {
                app_rule: None,
                closed: false,
                handle: 2,
                token: 20,
                title: "Two".into(),
                frame: [0, 0, 800, 600],
                focused: true,
                ready: true,
            },
        ]
    }
    #[test]
    fn group_row_remove_posts_membership_action_without_opening_the_window() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            {
                let mut s = window.state.borrow_mut();
                s.key = crate::custom_groups::key(1);
                let mut members = fixture_members();
                for m in &mut members {
                    m.ready = false;
                }
                s.update(window.handle, members, vec![], Backend::Dwm);
                assert_eq!(s.remove_target, Some((2, 20)));
            }
            assert_ne!(
                GetWindowLongPtrW(GetDlgItem(window.handle, ROW_REMOVE as i32), GWL_STYLE) as u32
                    & WS_VISIBLE,
                0
            );
            SendMessageW(
                window.handle,
                WM_COMMAND,
                ROW_REMOVE,
                GetDlgItem(window.handle, ROW_REMOVE as i32) as isize,
            );
            let actions = window.take_actions();
            assert_eq!(actions.len(), 1);
            assert_eq!(
                (actions[0].action, actions[0].handle, actions[0].token),
                (REMOVE_FROM_GROUP, 2, 20)
            );
            let mut s = window.state.borrow_mut();
            s.list_visible = false;
            s.layout(window.handle);
            assert!(s.remove_target.is_none());
        }
    }
    #[test]
    fn closed_placeholders_cannot_raise_activate_or_attach_to_a_reopened_window() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            {
                let mut s = window.state.borrow_mut();
                s.key = crate::custom_groups::key(1);
                let mut members = fixture_members();
                members[0].token = 0;
                members[0].ready = false;
                members[0].focused = false;
                members[1].ready = false;
                s.update(window.handle, members, vec![], Backend::Dwm);
            }
            let before = window
                .state
                .borrow()
                .entries
                .iter()
                .map(|e| e.data.handle)
                .collect::<Vec<_>>();
            window.state.borrow_mut().raise_preview(window.handle, 1);
            hover_list_row(
                window.handle,
                GetDlgItem(window.handle, WINDOWS as i32),
                Some((1, 0)),
            );
            assert_eq!(
                window
                    .state
                    .borrow()
                    .entries
                    .iter()
                    .map(|e| e.data.handle)
                    .collect::<Vec<_>>(),
                before
            );
            send(window.handle, &window.state, OPEN_ONLY, 1, 0);
            send(window.handle, &window.state, OPEN_ONLY, 1, 999);
            assert!(window.take_actions().is_empty());
            let list = GetDlgItem(window.handle, WINDOWS as i32);
            SendMessageW(list, LB_SETCURSEL, 0, 0);
            SendMessageW(
                window.handle,
                WM_COMMAND,
                WINDOWS | ((LBN_SELCHANGE as usize) << 16),
                list as isize,
            );
            assert_eq!(
                windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(
                    window.handle,
                    ONLY as i32
                )),
                0
            );
            assert_eq!(window.state.borrow().remove_target, Some((1, 0)));
            SendMessageW(
                window.handle,
                WM_COMMAND,
                ROW_REMOVE,
                GetDlgItem(window.handle, ROW_REMOVE as i32) as isize,
            );
            let actions = window.take_actions();
            assert_eq!(actions.len(), 1);
            assert_eq!(actions[0].action, REMOVE_FROM_GROUP);
        }
    }
    #[test]
    fn replacement_is_available_only_on_unavailable_group_rows_and_posts_the_exact_slot() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                0,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!owner.is_null());
            let window = Window::new(owner).unwrap();
            let mut members = fixture_members();
            members[0].token = 0;
            members[0].closed = true;
            for member in &mut members {
                member.ready = false;
            }
            {
                let mut s = window.state.borrow_mut();
                s.key = crate::custom_groups::key(7);
                s.update(window.handle, members.clone(), vec![], Backend::Dwm);
                let targets = s
                    .row_replacements
                    .iter()
                    .filter_map(|(_, target)| *target)
                    .collect::<Vec<_>>();
                assert_eq!(targets, vec![(1, 0)]);
                let button = s.row_replacements[0].0;
                assert_ne!(GetWindowLongPtrW(button, GWL_STYLE) as u32 & WS_VISIBLE, 0);
            }
            // A live source cannot be redirected into the placeholder replacement path.
            send(window.handle, &window.state, REPLACE_CLOSED, 2, 20);
            let mut message = std::mem::zeroed();
            assert_eq!(
                PeekMessageW(
                    &mut message,
                    owner,
                    REPLACE_GROUP_WINDOW,
                    REPLACE_GROUP_WINDOW,
                    PM_REMOVE
                ),
                0
            );
            SendMessageW(window.handle, WM_COMMAND, ROW_REPLACE, 0);
            assert_ne!(
                PeekMessageW(
                    &mut message,
                    owner,
                    REPLACE_GROUP_WINDOW,
                    REPLACE_GROUP_WINDOW,
                    PM_REMOVE
                ),
                0
            );
            assert_eq!((message.wParam, message.lParam), (7, 1));
            assert!(window.take_actions().is_empty());
            {
                let mut s = window.state.borrow_mut();
                members[0].token = 10;
                members[0].closed = false;
                s.update(window.handle, members, vec![], Backend::Dwm);
                assert!(s
                    .row_replacements
                    .iter()
                    .all(|(button, target)| target.is_none()
                        && GetWindowLongPtrW(*button, GWL_STYLE) as u32 & WS_VISIBLE == 0));
            }
            drop(window);
            DestroyWindow(owner);
        }
    }
    #[test]
    fn replacement_buttons_target_each_closed_slot_but_not_a_not_running_app_rule() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let mut members = fixture_members();
            for member in &mut members {
                member.token = 0;
                member.ready = false;
                member.closed = true;
            }
            let mut rule = members[0].clone();
            rule.handle = 99;
            rule.closed = false;
            rule.app_rule = Some(r"C:\Apps\notepad++.exe".into());
            members.push(rule);
            let mut s = window.state.borrow_mut();
            s.key = crate::custom_groups::key(7);
            s.update(window.handle, members, vec![], Backend::Dwm);
            let targets = s
                .row_replacements
                .iter()
                .filter_map(|(_, target)| *target)
                .collect::<Vec<_>>();
            assert_eq!(targets, vec![(1, 0), (2, 0)]);
            for (button, target) in &s.row_replacements {
                if target.is_some() {
                    assert_ne!(GetWindowLongPtrW(*button, GWL_STYLE) as u32 & WS_VISIBLE, 0);
                }
            }
        }
    }
    #[test]
    fn every_visible_group_row_has_remove_without_hover_or_selection() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let mut members = fixture_members();
            members[0].token = 0;
            for member in &mut members {
                member.ready = false;
            }
            for _ in 0..3 {
                let mut s = window.state.borrow_mut();
                s.key = crate::custom_groups::key(1);
                s.update(window.handle, members.clone(), vec![], Backend::Dwm);
                let targets = s
                    .row_removals
                    .iter()
                    .filter_map(|(button, target)| {
                        if target.is_some() {
                            assert_ne!(
                                GetWindowLongPtrW(*button, GWL_STYLE) as u32 & WS_VISIBLE,
                                0
                            );
                        }
                        *target
                    })
                    .chain(s.remove_target)
                    .collect::<Vec<_>>();
                for member in &members {
                    assert!(targets.contains(&(member.handle, member.token)));
                }
            }
            let index = window
                .state
                .borrow()
                .row_removals
                .iter()
                .position(|(_, target)| *target == Some((1, 0)))
                .unwrap();
            SendMessageW(window.handle, WM_COMMAND, EXTRA_ROW_REMOVE + index, 0);
            let actions = window.take_actions();
            assert_eq!(actions.len(), 1);
            assert_eq!(
                (actions[0].action, actions[0].handle, actions[0].token),
                (REMOVE_FROM_GROUP, 1, 0)
            );
            let mut s = window.state.borrow_mut();
            s.list_visible = false;
            s.layout(window.handle);
            for (button, target) in &s.row_removals {
                assert!(target.is_none());
                assert_eq!(GetWindowLongPtrW(*button, GWL_STYLE) as u32 & WS_VISIBLE, 0);
            }
        }
    }
    #[test]
    fn closed_row_remove_remains_targeted_across_periodic_updates_without_changing_preview_selection(
    ) {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let mut members = fixture_members();
            members[0].token = 0;
            members[0].ready = false;
            members[0].focused = false;
            members[1].ready = false;
            {
                let mut s = window.state.borrow_mut();
                s.key = crate::custom_groups::key(1);
                s.update(window.handle, members.clone(), vec![], Backend::Dwm);
                assert_eq!(s.selected, Some(2));
            }
            hover_list_row(
                window.handle,
                GetDlgItem(window.handle, WINDOWS as i32),
                Some((1, 0)),
            );
            for n in 0..4 {
                let mut s = window.state.borrow_mut();
                members[1].title = format!("Live {n}");
                s.update(window.handle, members.clone(), vec![], Backend::Dwm);
                assert_eq!(s.selected, Some(2));
                assert_eq!(s.remove_target, Some((1, 0)));
                let list = GetDlgItem(window.handle, WINDOWS as i32);
                let button = GetDlgItem(window.handle, ROW_REMOVE as i32);
                // Visibility alone is insufficient: list repaints must exclude the overlay.
                assert_ne!(
                    GetWindowLongPtrW(list, GWL_STYLE) as u32 & WS_CLIPSIBLINGS,
                    0
                );
                assert_ne!(
                    GetWindowLongPtrW(button, GWL_STYLE) as u32 & WS_CLIPSIBLINGS,
                    0
                );
                assert_eq!(GetWindow(window.handle, GW_CHILD), button);
                assert_ne!(
                    GetWindowLongPtrW(GetDlgItem(window.handle, ROW_REMOVE as i32), GWL_STYLE)
                        as u32
                        & WS_VISIBLE,
                    0
                );
            }
            SendMessageW(
                window.handle,
                WM_COMMAND,
                ROW_REMOVE,
                GetDlgItem(window.handle, ROW_REMOVE as i32) as isize,
            );
            let actions = window.take_actions();
            assert_eq!(actions.len(), 1);
            assert_eq!(
                (actions[0].action, actions[0].handle, actions[0].token),
                (REMOVE_FROM_GROUP, 1, 0)
            );
        }
    }
    #[test]
    fn spread_hover_scroll_and_detail_click_keep_selection_passive_until_open_only() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let h = window.handle;
            let mut members = (1..=40)
                .map(|id| Member {
                    app_rule: None,
                    closed: false,
                    handle: id,
                    token: id * 10,
                    title: format!("Explorer {id}"),
                    frame: [0, 0, 1200, 800],
                    focused: false,
                    ready: false,
                })
                .collect::<Vec<_>>();
            {
                let mut s = window.state.borrow_mut();
                s.update(h, members.clone(), vec![[0, 0, 1920, 1080]], Backend::Dwm);
                // Hidden HWND and unready fake sources avoid desktop manipulation/capture.
                s.visible = true;
                s.spread = true;
                s.selected = Some(40);
                s.layout(h);
            }
            let point = {
                let s = window.state.borrow();
                let card = &s.spread_layout.as_ref().unwrap().cards[0];
                (card.area[0] + 5, card.area[1] + 5)
            };
            let focus = GetFocus();
            let packed = |x: i32, y: i32| (((y as u16 as u32) << 16) | x as u16 as u32) as isize;
            SendMessageW(h, WM_MOUSEMOVE, 0, packed(point.0, point.1));
            assert_eq!(GetFocus(), focus);
            assert_eq!(window.state.borrow().selected, Some(1));
            assert!(window.state.borrow().actions.is_empty());
            SendMessageW(
                h,
                WM_KEYDOWN,
                windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_END as usize,
                0,
            );
            assert_eq!(window.state.borrow().selected, Some(40));
            let scroll = window.state.borrow().spread_offset;
            assert!(scroll > 0);
            members.reverse();
            members[0].title = "Renamed Explorer".into();
            window
                .state
                .borrow_mut()
                .update(h, members, vec![[0, 0, 1920, 1080]], Backend::Dwm);
            assert_eq!(window.state.borrow().spread_offset, scroll);
            assert!(window.state.borrow().actions.is_empty());
            let point = {
                let s = window.state.borrow();
                let a = s.spread_layout.as_ref().unwrap().detail;
                (a[0] + 5, a[1] + 5)
            };
            SendMessageW(h, WM_LBUTTONUP, 0, packed(point.0, point.1));
            let actions = window.take_actions();
            assert_eq!(actions.len(), 1);
            assert_eq!(
                (actions[0].action, actions[0].handle, actions[0].token),
                (OPEN_ONLY, 40, 400)
            );
            assert!(!window.state.borrow().visible);
        }
    }
    #[test]
    fn blur_peer_follows_hidden_flyout_bounds_and_is_hidden_on_dismissal() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            window.update(
                fixture_members(),
                vec![[0, 0, 1920, 1080]],
                Backend::Dwm,
                [0, 100, 360, 250],
            );
            let peer = window.state.borrow().underlay.as_ref().unwrap().handle;
            let mut front = RECT::default();
            let mut back = RECT::default();
            GetWindowRect(window.handle, &mut front);
            GetWindowRect(peer, &mut back);
            assert_eq!(
                [front.left, front.top, front.right, front.bottom],
                [back.left, back.top, back.right, back.bottom]
            );
            assert_eq!(
                GetWindow(peer, GW_OWNER),
                GetWindow(window.handle, GW_OWNER)
            );
            window.hide();
            assert_eq!(IsWindowVisible(peer), 0);
            assert_eq!(IsWindowVisible(window.handle), 0);
        }
    }
    #[test]
    fn clear_flyout_keeps_client_hit_testing_without_layered_or_clickthrough_styles() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let ex = GetWindowLongPtrW(window.handle, GWL_EXSTYLE) as u32;
            assert_eq!(ex & (WS_EX_LAYERED | WS_EX_TRANSPARENT), 0);
            let mut r = RECT::default();
            GetWindowRect(window.handle, &mut r);
            let packed =
                ((((r.top + 12) as u16 as u32) << 16) | (r.left + 12) as u16 as u32) as isize;
            assert_eq!(
                SendMessageW(window.handle, WM_NCHITTEST, 0, packed),
                HTCLIENT as isize
            );
            assert_eq!(IsWindowVisible(window.handle), 0);
        }
    }
    #[test]
    fn name_hover_highlights_matching_preview_without_confirming_or_moving_focus() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            window.update(
                fixture_members(),
                vec![[0, 0, 1920, 1080]],
                Backend::Dwm,
                [0, 100, 360, 250],
            );
            let list = GetDlgItem(window.handle, WINDOWS as i32);
            let focus = GetFocus();
            let selected = window.state.borrow().selected;
            hover_list_row(window.handle, list, Some((1, 999)));
            assert_eq!(window.state.borrow().selected, selected);
            hover_list_row(window.handle, list, Some((1, 10)));
            let state = window.state.borrow();
            assert_eq!(state.selected, Some(1));
            assert_eq!(state.hover, Some(1));
            assert_eq!(state.scene.windows.last().map(|w| w.0), Some(1));
            assert_eq!(SendMessageW(list, LB_GETCURSEL, 0, 0), 0);
            assert!(state.actions.is_empty());
            assert_eq!(GetFocus(), focus);
            assert_eq!(IsWindowVisible(window.handle), 0);
        }
    }
    #[test]
    fn collapsed_list_reclaims_space_and_stays_hidden_when_titles_update() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            let mut members = fixture_members();
            window.update(
                members.clone(),
                vec![[0, 0, 1920, 1080]],
                Backend::Dwm,
                [0, 100, 360, 250],
            );
            let list = GetDlgItem(window.handle, WINDOWS as i32);
            let shown = window.state.borrow().canvas(window.handle);
            {
                let mut s = window.state.borrow_mut();
                s.list_visible = false;
                s.layout(window.handle);
            }
            let hidden = window.state.borrow().canvas(window.handle);
            assert!(hidden[2] >= shown[2] && hidden[3] >= shown[3]);
            assert!(hidden[2] > shown[2] || hidden[3] > shown[3]);
            assert_eq!(GetWindowLongPtrW(list, GWL_STYLE) as u32 & WS_VISIBLE, 0);
            members[0].title = "Renamed while collapsed".into();
            window.update(
                members,
                vec![[0, 0, 1920, 1080]],
                Backend::Dwm,
                [0, 100, 360, 250],
            );
            assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 2);
            assert_eq!(GetWindowLongPtrW(list, GWL_STYLE) as u32 & WS_VISIBLE, 0);
            {
                let mut s = window.state.borrow_mut();
                s.list_visible = true;
                s.layout(window.handle);
            }
            assert_ne!(GetWindowLongPtrW(list, GWL_STYLE) as u32 & WS_VISIBLE, 0);
            assert_eq!(window.state.borrow().canvas(window.handle), shown);
            assert_eq!(IsWindowVisible(window.handle), 0);
        }
    }
    #[test]
    fn list_click_target_uses_real_row_bounds_not_nearest_row_in_blank_space() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            window.update(
                fixture_members(),
                vec![[0, 0, 1920, 1080]],
                Backend::Dwm,
                [0, 100, 360, 250],
            );
            let list = GetDlgItem(window.handle, WINDOWS as i32);
            let mut first = RECT::default();
            let mut last = RECT::default();
            SendMessageW(list, LB_GETITEMRECT, 0, &mut first as *mut _ as isize);
            SendMessageW(list, LB_GETITEMRECT, 1, &mut last as *mut _ as isize);
            let packed = |x: i32, y: i32| (((y as u16 as u32) << 16) | x as u16 as u32) as isize;
            assert_eq!(
                list_target_at(list, window.handle, packed(first.left + 4, first.top + 4)),
                Some((1, 10))
            );
            assert_eq!(
                list_target_at(list, window.handle, packed(first.left + 4, last.bottom + 4)),
                None
            );
            assert_eq!(
                list_target_at(list, window.handle, packed(-1, first.top + 4)),
                None
            );
        }
    }
    #[test]
    fn hidden_flyout_keeps_titles_through_repeated_updates_and_rename() {
        // Hidden window only: no activation, preview capture, or source window movement.
        unsafe {
            let window = Window::new(null_mut()).expect("create hidden flyout");
            let members = vec![
                Member {
                    app_rule: None,
                    closed: false,
                    handle: 1,
                    token: 1,
                    title: "First window".into(),
                    frame: [0, 0, 800, 600],
                    focused: false,
                    ready: true,
                },
                Member {
                    app_rule: None,
                    closed: false,
                    handle: 2,
                    token: 2,
                    title: "Second window".into(),
                    frame: [20, 20, 820, 620],
                    focused: true,
                    ready: true,
                },
            ];
            let update = |rows: Vec<Member>| {
                window.update(
                    rows,
                    vec![[0, 0, 1920, 1080]],
                    Backend::Dwm,
                    [0, 100, 360, 250],
                )
            };
            update(members.clone());
            let list = GetDlgItem(window.handle, WINDOWS as i32);
            assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 2);
            let mut title = [0u16; 64];
            let len = SendMessageW(list, LB_GETTEXT, 0, title.as_mut_ptr() as isize);
            assert_eq!(
                String::from_utf16_lossy(&title[..len as usize]),
                "First window"
            );
            update(members.clone());
            assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 2);
            let mut renamed = members;
            renamed[0].title = "Renamed window".into();
            update(renamed);
            let len = SendMessageW(list, LB_GETTEXT, 0, title.as_mut_ptr() as isize);
            assert_eq!(
                String::from_utf16_lossy(&title[..len as usize]),
                "Renamed window"
            );
            assert_eq!(IsWindowVisible(window.handle), 0);
        }
    }
}

#[cfg(test)]
mod exclusion_tests {
    use super::*;
    #[test]
    fn excluded_group_slot_cannot_open_park_close_add_or_replace() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            {
                let mut state = window.state.borrow_mut();
                state.key = "custom-group:1".into();
                state.update(
                    window.handle,
                    vec![Member {
                        app_rule: None,
                        closed: false,
                        handle: 123,
                        token: 0,
                        title: "App excluded — Editor".into(),
                        frame: [0, 0, 100, 100],
                        focused: false,
                        ready: false,
                    }],
                    vec![[0, 0, 1920, 1080]],
                    Backend::Dwm,
                );
            }
            for action in [
                OPEN_ONLY,
                PARK_ONE,
                CLOSE_ONE,
                ADD_TO_GROUP,
                EXCLUDE_APP,
                REPLACE_CLOSED,
            ] {
                send(window.handle, &window.state, action, 123, 0);
                assert!(window.take_actions().is_empty());
            }
            send(window.handle, &window.state, REMOVE_FROM_GROUP, 123, 0);
            assert_eq!(window.take_actions()[0].action, REMOVE_FROM_GROUP);
        }
    }
}

#[cfg(test)]
mod app_rule_requests {
    use super::*;
    #[test]
    fn app_removal_retains_rule_and_group_identity_even_after_flyout_switches() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            {
                let mut s = window.state.borrow_mut();
                s.key = "custom-group:12".into();
                s.update(
                    window.handle,
                    vec![Member {
                        app_rule: Some(r"C:\Apps\Editor.exe".into()),
                        closed: false,
                        handle: u64::MAX,
                        token: 0,
                        title: "Editor — Not running".into(),
                        frame: [0, 0, 400, 300],
                        focused: false,
                        ready: false,
                    }],
                    vec![[0, 0, 1920, 1080]],
                    Backend::Dwm,
                );
            }
            send(window.handle, &window.state, REMOVE_FROM_GROUP, u64::MAX, 0);
            window.state.borrow_mut().key = "custom-group:99".into();
            let requests = window.take_actions();
            assert_eq!(requests[0].context, "custom-group:12");
            assert_eq!(requests[0].app_rule.as_deref(), Some(r"C:\Apps\Editor.exe"));
            send(window.handle, &window.state, OPEN_ONLY, u64::MAX, 0);
            assert!(window.take_actions().is_empty());
        }
    }
}

#[cfg(test)]
mod membership_shortcut_tests {
    use super::*;
    #[test]
    fn toolbar_and_row_action_ids_are_distinct() {
        let ids = [
            SPREAD,
            OPEN,
            ONLY,
            CLOSE,
            STATUS,
            WINDOWS,
            LIST_TOGGLE,
            GRID_SCROLL,
            GROUP_OPTIONS,
            ROW_REMOVE,
            EDIT_MEMBERS,
        ];
        assert_eq!(
            ids.iter().collect::<std::collections::HashSet<_>>().len(),
            ids.len()
        );
    }
    #[test]
    fn flyout_edit_shortcut_posts_direct_membership_action_for_its_group() {
        unsafe {
            let window = Window::new(null_mut()).unwrap();
            window.state.borrow_mut().key = "custom-group:42".into();
            SendMessageW(window.handle, WM_COMMAND, EDIT_MEMBERS, 0);
            let mut message = MSG::default();
            assert_ne!(
                PeekMessageW(
                    &mut message,
                    null_mut(),
                    EDIT_GROUP_MEMBERS,
                    EDIT_GROUP_MEMBERS,
                    PM_REMOVE
                ),
                0
            );
            assert_eq!(message.wParam, 42);
            assert!(window.take_actions().is_empty());
        }
    }
}

#[cfg(test)]
mod group_header_tests {
    use super::*;
    #[test]
    fn group_actions_are_at_top_and_clear_both_toolbar_and_preview_at_narrow_and_wide_widths() {
        unsafe {
            for width in [360, 900] {
                let window = Window::new(null_mut()).unwrap();
                let h = window.handle;
                window.state.borrow_mut().key = "custom-group:7".into();
                SetWindowPos(
                    h,
                    null_mut(),
                    0,
                    0,
                    width,
                    640,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                window.state.borrow_mut().layout(h);
                let rect = |id: usize| {
                    let mut r = RECT::default();
                    GetWindowRect(GetDlgItem(h, id as i32), &mut r);
                    MapWindowPoints(null_mut(), h, &mut r as *mut _ as *mut POINT, 2);
                    r
                };
                let edit = rect(EDIT_MEMBERS);
                let options = rect(GROUP_OPTIONS);
                let open = rect(ONLY);
                let canvas = window.state.borrow().canvas(h);
                assert!(edit.top >= 0);
                assert_eq!(edit.top, options.top);
                assert!(edit.right <= options.left);
                assert!(edit.bottom <= open.top);
                assert!(options.bottom < canvas[1]);
            }
        }
    }
}
