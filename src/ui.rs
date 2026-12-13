mod activation_ui;
mod app_membership_ui;
mod apps_ui;
mod auto_hide_ui;
mod background_ui;
mod custom_ui;
mod dock_ui;
mod enrollment_ui;
mod exclusions_ui;
mod focus_ui;
mod group_actions;
mod group_drag_ui;
mod group_flow;
mod group_order_ui;
mod layout_ui;
mod membership_ui;
mod panel_menu;
mod parking_ui;
mod peek_ui;
mod preferences_ui;
mod preview_size_ui;
mod replacement_ui;
mod settings_ui;
mod startup_ui;
mod tracking_ui;
mod update_ui;
use crate::controls::*;
use crate::{
    platform::{self, wide, Candidate, Handle, Monitor},
    preview::{Backend, Renderer},
    recovery::Session,
};
use std::{
    cell::RefCell,
    path::PathBuf,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, SystemServices::SS_NOPREFIX, Threading::*},
    UI::{
        Controls::{SetScrollInfo, WM_MOUSELEAVE},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};

const HOTKEY: i32 = 41;
const SHOW_PANEL_HOTKEY: i32 = 42;
struct PendingParking {
    progress: crate::parking::Progress,
    deadline: crate::parking::Deadline,
    target: Option<crate::parking::Target>,
}
impl PendingParking {
    fn verifying(target: crate::parking::Target) -> Self {
        Self {
            progress: crate::parking::Progress::verifying(),
            deadline: crate::parking::Deadline::new(),
            target: Some(target),
        }
    }
    fn new() -> Self {
        Self {
            progress: crate::parking::Progress::new(),
            deadline: crate::parking::Deadline::new(),
            target: None,
        }
    }
}
struct Preview {
    custom_scope: Option<u64>,
    source: Candidate,
    chrome: crate::cards::Chrome,
    parking: Option<PendingParking>,
    presented: bool,
    identity: Option<crate::model::SavedWindow>,
    latest_placement: Option<crate::model::SavedWindow>,
    thumbnail: Renderer,
    state: String,
}

struct App {
    window: HWND,
    visuals: crate::appearance::Style,
    app_mode: bool,
    sidebar_mode: crate::sidebar_layout::Mode,
    panel: crate::panel_geometry::Options,
    preference_store: Option<crate::preferences::Store>,
    preferred_monitor: Option<String>,
    overview_list_visible: bool,
    hover_peek: bool,
    add_all_on_startup: bool,
    automatic_updates: bool,
    updates: crate::updater::Controller,
    update_window: Option<crate::update_window::Window>,
    startup_flow: crate::startup::Flow,
    startup_targets: Vec<(u64, custom_ui::SelectionTicket)>,
    preview_sizes: crate::preview_size::Settings,
    background: Option<crate::panel_background::Background>,
    background_swatches: Vec<crate::panel_background::Background>,
    peek: Option<crate::peek::Window>,
    peek_policy: crate::peek_model::Policy,
    preview_width: i32,
    resizing_sidebar: bool,
    auto_hide: crate::auto_hide::State,
    expanded_width: i32,
    auto_hide_button: Option<crate::sections::Button>,
    menu_button: Option<crate::sections::Button>,
    desktop_button: Option<crate::sections::Button>,
    new_group_button: Option<crate::sections::Button>,
    view_desktop_button: Option<crate::sections::Button>,
    desktop_return: Option<crate::desktop_view::Bookmark>,
    tiles: Vec<apps_ui::Tile>,
    group_drag: Option<crate::group_drag::Drag>,
    drag_preview: Option<crate::drag_preview::Window>,
    drag_preview_attempted: bool,
    app_focus: std::collections::HashMap<String, u64>,
    mini_order: std::collections::HashMap<String, Vec<(u64, u64, bool)>>,
    sidebar_hover: Option<(u64, u64)>,
    sidebar_mouse_tracking: bool,
    active_app: Option<String>,
    overview: Option<crate::spatial::Window>,
    overview_context: crate::spatial_model::OverviewContext,
    dock: Option<crate::dock::Dock>,
    dock_check: Instant,
    fullscreen_app: bool,
    tracking: crate::tracking::Tracker<crate::window_events::Source>,
    wake_refresh: crate::tracking::Refresh,
    focus_readiness: Option<crate::focus_flow::Readiness>,
    foreground_history: crate::focus_flow::History,
    minimize_handoff: crate::focus_flow::MinimizeHandoff,
    tracking_displays: Vec<crate::tracking::Display>,
    desktop_gate: crate::desktop::Gate,
    pending_minimize: Vec<(u64, Instant)>,
    parking_checks: std::collections::HashMap<u64, PendingParking>,
    minimize_groups: std::collections::HashMap<u64, u64>,
    ignore_minimize: std::collections::HashMap<u64, Instant>,
    scroll: i32,
    wheel_remainder: i32,
    controls: Vec<(usize, HWND)>,
    diagnostics: Option<crate::diagnostics::Window>,
    settings_window: Option<crate::settings_window::Window>,
    settings_save_error: Option<String>,
    font: HFONT,
    bold_font: HFONT,
    candidates: Vec<Candidate>,
    monitors: Vec<Monitor>,
    previews: Vec<Preview>,
    backend: Backend,
    selected: usize,
    active: Option<u64>,
    active_group: Option<crate::groups::Id>,
    groups: crate::groups::Book,
    custom_groups: crate::custom_groups::Book,
    excluded_apps: crate::app_exclusions::Book,
    active_custom: Option<u64>,
    custom_buttons: std::collections::HashMap<u64, crate::sections::Button>,
    custom_renderers: std::collections::HashMap<(String, u64, u64), Renderer>,
    view: crate::groups::View,
    density: crate::groups::Density,
    rows: Vec<crate::groups::Row>,
    group_controls: std::collections::HashMap<crate::groups::Id, crate::sections::Group>,
    app_controls: std::collections::HashMap<String, crate::sections::Button>,
    session: Session,
    activation_timer: bool,
    guard_handle: Option<Handle>,
    last_cpu: u64,
    last_sample: Instant,
    benchmark: Option<Instant>,
    performance: Option<crate::performance::Config>,
    performance_sources: Option<u32>,
    benchmark_seconds: u64,
    benchmark_sample: Option<(Instant, u64)>,
    peak_memory: usize,
    metrics: String,
    notice: String,
    hotkey: bool,
    scale: f64,
}

impl App {
    fn control(&self, id: usize) -> HWND {
        self.controls
            .iter()
            .find(|x| x.0 == id)
            .map(|x| x.1)
            .unwrap_or(null_mut())
    }
    fn px(&self, n: i32) -> i32 {
        (n as f64 * self.scale).round() as i32
    }
    unsafe fn create_controls(&mut self) -> Result<(), String> {
        self.publish_panel_options();
        self.visuals.set_sidebar_background(self.background);
        self.diagnostics = Some(crate::diagnostics::Window::new(self.window)?);
        for (id, class, label, style) in [
            (SOURCE, "COMBOBOX", "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL),
            (ADD, "BUTTON", "Add and park", BS_PUSHBUTTON as u32),
            (VIEW,"BUTTON","View…",BS_PUSHBUTTON as u32),
            (GROUPS,"BUTTON","Groups…",BS_PUSHBUTTON as u32),


            (DIAG_METRICS,"STATIC","",SS_NOPREFIX),
            (DIAG_STATUS,"STATIC","",SS_NOPREFIX),
            (DIAG_SELECTED,"STATIC","No window selected",SS_NOPREFIX),
            (DIAG_HELP,"STATIC","Manual add and experiments. App tiles open all windows; use the overview for individual actions. Closing Diagnostics keeps the sidebar running.",SS_NOPREFIX),
            (
                AUTO,
                "BUTTON",
                "Pause",
                BS_PUSHBUTTON as u32,
            ),
            (REFRESH, "BUTTON", "Refresh windows", BS_PUSHBUTTON as u32),
            (
                MONITOR,
                "COMBOBOX",
                "",
                CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
            ),
            (MODE, "COMBOBOX", "", CBS_DROPDOWNLIST as u32),
            (BACKEND, "COMBOBOX", "", CBS_DROPDOWNLIST as u32),
            (APPLY, "BUTTON", "Apply experiment", BS_PUSHBUTTON as u32),
            (RESTORE, "BUTTON", "Activate selected", BS_PUSHBUTTON as u32),
            (
                REMOVE,
                "BUTTON",
                "Stop managing selected window",
                BS_PUSHBUTTON as u32,
            ),
            (
                RESTORE_ALL,
                "BUTTON",
                "Stop",
                BS_PUSHBUTTON as u32,
            ),
        ] {
            let parent=if matches!(id,SOURCE|ADD|REFRESH|BACKEND|MODE|APPLY|RESTORE|REMOVE|MONITOR|DIAG_METRICS|DIAG_STATUS|DIAG_SELECTED|DIAG_HELP) {self.diagnostics.as_ref().unwrap().handle} else {self.window};
            let h = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | (if matches!(id,VIEW|GROUPS) {0}else{WS_VISIBLE}) | (if class=="STATIC" {0}else{WS_TABSTOP}) | style,
                0,
                0,
                0,
                0,
                parent,
                id as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            if h.is_null() {return Err(platform::err("Create sidebar control"));}
            if class == "BUTTON" { crate::appearance::style_button(h); }
            self.controls.push((id, h));
        }
        for label in [
            "Show original (experiment)",
            "Move off-screen (experimental)",
            "Minimize (experimental)",
            "Hide (experimental)",
        ] {
            SendMessageW(
                self.control(MODE),
                CB_ADDSTRING,
                0,
                wide(label).as_ptr() as isize,
            );
        }
        SendMessageW(self.control(MODE), CB_SETCURSEL, 0, 0);
        for label in ["Preview: DWM", "Preview: Windows.Graphics.Capture (10 fps)"] {
            SendMessageW(
                self.control(BACKEND),
                CB_ADDSTRING,
                0,
                wide(label).as_ptr() as isize,
            );
        }
        SendMessageW(self.control(BACKEND), CB_SETCURSEL, 0, 0);
        let menu = crate::sections::Button::new(self.window, DIAGNOSTICS, "Menu", self.font)?;
        self.controls.push((DIAGNOSTICS, menu.handle));
        self.menu_button = Some(menu);
        let desktop =
            crate::sections::Button::new(self.window, SHOW_DESKTOP, "Add all windows", self.font)?;
        self.controls.push((SHOW_DESKTOP, desktop.handle));
        self.desktop_button = Some(desktop);
        let new_group = crate::sections::Button::new(self.window, NEW_GROUP, "+ Group", self.font)?;
        new_group.hint("New custom group from all staged windows");
        self.controls.push((NEW_GROUP, new_group.handle));
        self.new_group_button = Some(new_group);
        let view_desktop =
            crate::sections::Button::new(self.window, VIEW_DESKTOP, "Show desktop", self.font)?;
        self.controls.push((VIEW_DESKTOP, view_desktop.handle));
        self.view_desktop_button = Some(view_desktop);
        self.auto_hide_button = Some(crate::sections::Button::new(
            self.window,
            SIDEBAR_AUTO_HIDE,
            "Enable auto-hide",
            self.font,
        )?);
        self.refresh_monitors();
        self.refresh_windows();
        self.update_font();
        SendMessageW(
            self.control(BACKEND),
            CB_SETCURSEL,
            usize::from(self.backend == Backend::Wgc),
            0,
        );
        self.hotkey = RegisterHotKey(
            self.window,
            HOTKEY,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_F12 as u32,
        ) != 0;
        if !self.hotkey {
            self.notice = "Emergency hotkey is in use. Placement experiments disabled.".into();
        }
        if RegisterHotKey(
            self.window,
            SHOW_PANEL_HOTKEY,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_F11 as u32,
        ) == 0
        {
            self.notice
                .push_str(" Show shortcut unavailable; use the sidebar menu.");
            eprintln!("Ctrl+Alt+F11 is already in use; use the visible sidebar menu; this shell panel has no taskbar button.");
        }
        SetTimer(self.window, 1, 1000, None);
        Ok(())
    }
    unsafe fn update_font(&mut self) {
        self.scale = GetDpiForWindow(self.window).max(96) as f64 / 96.;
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
        for (_, h) in &self.controls {
            if GetParent(*h) == self.window {
                SendMessageW(*h, WM_SETFONT, font as usize, 1);
            }
        }
        for g in self.group_controls.values() {
            g.font(font);
        }
        for b in self.app_controls.values() {
            b.font(font);
        }
        if let Some(b) = &self.auto_hide_button {
            b.font(font);
        }
        for p in &self.previews {
            p.chrome.menu.font(font);
            SendMessageW(p.chrome.button, WM_SETFONT, font as usize, 1);
        }
        if !self.font.is_null() {
            DeleteObject(self.font);
        }
        self.font = font;
        let bold = CreateFontW(
            -self.px(14),
            0,
            0,
            0,
            600,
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
        if !self.bold_font.is_null() {
            DeleteObject(self.bold_font);
        }
        self.bold_font = bold;
        if let Some(d) = &self.diagnostics {
            d.layout();
        }
    }
    unsafe fn refresh_windows(&mut self) {
        self.candidates = platform::windows()
            .into_iter()
            .filter(|c| !self.user_excluded(c.handle))
            .collect();
        SendMessageW(self.control(SOURCE), CB_RESETCONTENT, 0, 0);
        for c in &self.candidates {
            SendMessageW(
                self.control(SOURCE),
                CB_ADDSTRING,
                0,
                wide(&c.title).as_ptr() as isize,
            );
        }
        SendMessageW(self.control(SOURCE), CB_SETCURSEL, 0, 0);
    }
    unsafe fn refresh_monitors(&mut self) {
        self.set_monitors(platform::monitors());
    }
    unsafe fn set_monitors(&mut self, monitors: Vec<Monitor>) {
        self.monitors = monitors;
        if self.tracking_displays.is_empty() {
            self.tracking_displays = Self::display_signature(&self.monitors);
        }
        SendMessageW(self.control(MONITOR), CB_RESETCONTENT, 0, 0);
        for m in &self.monitors {
            SendMessageW(
                self.control(MONITOR),
                CB_ADDSTRING,
                0,
                wide(&format!("Place panel: {}", m.label)).as_ptr() as isize,
            );
        }
        let index = self
            .preferred_monitor
            .as_ref()
            .and_then(|name| self.monitors.iter().position(|m| &m.label == name))
            .unwrap_or(0);
        SendMessageW(self.control(MONITOR), CB_SETCURSEL, index, 0);
    }
    unsafe fn move_to_monitor(&mut self) {
        self.cancel_peek();
        let i = SendMessageW(self.control(MONITOR), CB_GETCURSEL, 0, 0) as usize;
        if let Some(m) = self.monitors.get(i) {
            let r = m.area;
            let mut current = RECT::default();
            GetWindowRect(self.window, &mut current);
            let start = self.panel.side.strip(
                [r.left, r.top, r.right, r.bottom],
                (current.right - current.left).min(r.right - r.left),
            );
            // First cross the monitor boundary, then read the target window DPI.
            SetWindowPos(
                self.window,
                null_mut(),
                start[0],
                r.top + 8,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            self.scale = GetDpiForWindow(self.window).max(96) as f64 / 96.;
            self.publish_panel_options();
            let width = self
                .px(if self.sidebar_mode == crate::sidebar_layout::Mode::Icons {
                    crate::sidebar_layout::RAIL_WIDTH
                } else {
                    self.preview_width
                })
                .min(r.right - r.left - 16);
            SetWindowPos(
                self.window,
                null_mut(),
                self.panel
                    .side
                    .strip([r.left, r.top, r.right, r.bottom], width)[0],
                r.top + 8,
                width,
                (r.bottom - r.top - 16).max(200),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        if let Err(error) = self.place_dock() {
            self.notice = error;
        }
    }
    fn sidebar_content_width(&self) -> i32 {
        unsafe {
            let mut outer = RECT::default();
            let mut client = RECT::default();
            GetWindowRect(self.window, &mut outer);
            GetClientRect(self.window, &mut client);
            if self.app_mode {
                crate::sidebar_layout::content_width(
                    self.sidebar_mode,
                    outer.right - outer.left,
                    client.right,
                    GetSystemMetricsForDpi(SM_CXVSCROLL, GetDpiForWindow(self.window).max(96)),
                )
            } else {
                client.right
            }
        }
    }
    fn sidebar_metrics(&self) -> crate::sidebar_layout::Metrics {
        crate::sidebar_layout::metrics(
            self.sidebar_mode,
            (self.sidebar_content_width() as f64 / self.scale).round() as i32,
        )
    }
    unsafe fn remember_preview_width(&mut self) {
        if self.sidebar_mode == crate::sidebar_layout::Mode::Previews {
            let mut r = RECT::default();
            GetWindowRect(self.window, &mut r);
            self.preview_width = ((r.right - r.left) as f64 / self.scale).round() as i32;
        }
    }
    unsafe fn set_sidebar_mode(&mut self, mode: crate::sidebar_layout::Mode) {
        self.cancel_peek();
        if self.sidebar_mode == mode {
            return;
        }
        self.reveal_panel();
        self.remember_preview_width();
        self.apply_sidebar_mode(mode);
        self.expanded_width = if mode == crate::sidebar_layout::Mode::Icons {
            crate::sidebar_layout::RAIL_WIDTH
        } else {
            self.preview_width
        };
        let width = self.px(self.expanded_width);
        let mut bounds = RECT::default();
        GetWindowRect(self.window, &mut bounds);
        SetWindowPos(
            self.window,
            null_mut(),
            0,
            0,
            width,
            bounds.bottom - bounds.top,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
        );
        if let Err(e) = self.place_dock() {
            self.notice = e;
        }
        self.layout();
    }
    unsafe fn apply_sidebar_mode(&mut self, mode: crate::sidebar_layout::Mode) {
        if self.sidebar_mode == mode {
            return;
        }
        if let Some(overview) = &self.overview {
            overview.hide();
        }
        self.sidebar_mode = mode;
        self.scroll = 0;
        self.sidebar_hover = None;
    }
    fn viewport(&self) -> [i32; 4] {
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.window, &mut r);
        }
        [
            0,
            self.px(if self.app_mode {
                self.sidebar_metrics().header
            } else {
                230
            }),
            self.sidebar_content_width(),
            r.bottom,
        ]
    }
    fn metadata(&self) -> Vec<crate::groups::Window> {
        self.previews
            .iter()
            .map(|p| crate::groups::Window {
                handle: p.source.handle,
                app_key: p.chrome.app_key.clone(),
                app_name: p.chrome.app_name.clone(),
            })
            .collect()
    }
    fn row_area(&self, row: &crate::groups::Row) -> [i32; 4] {
        let v = self.viewport();
        let top = v[1] + self.px(row.top) - self.scroll;
        [
            self.px(10),
            top,
            v[2] - self.px(10),
            top + self.px(row.height),
        ]
    }
    fn card_area(&self, i: usize) -> [i32; 4] {
        if self.app_mode {
            return self.tile_for_preview(i);
        }
        let Some(p) = self.previews.get(i) else {
            return [0, -10000, 0, -9990];
        };
        self.rows
            .iter()
            .find(|r| r.kind == crate::groups::Kind::Window(p.source.handle))
            .map(|r| {
                let mut a = self.row_area(r);
                a[3] -= self.px(6);
                a
            })
            .unwrap_or([0, -10000, 0, -9990])
    }
    fn content_height(&self) -> i32 {
        if self.app_mode {
            return self.px(self.tiles.len() as i32 * self.sidebar_metrics().step);
        }
        self.rows
            .last()
            .map(|r| self.px(r.top + r.height))
            .unwrap_or(0)
    }
    unsafe fn scroll_to(&mut self, value: i32) {
        self.cancel_peek();
        let v = self.viewport();
        let max = crate::model::scroll_limit(1, self.content_height(), v[3] - v[1]);
        self.scroll = value.clamp(0, max);
        self.layout();
    }
    unsafe fn reveal_selected(&mut self) {
        if let Some(p) = self.previews.get(self.selected) {
            if let Some(id) = self.groups.of(p.source.handle) {
                if let Ok(g) = self.groups.group_mut(id) {
                    g.collapsed = false;
                }
            }
            self.groups.collapsed_apps.remove(&p.chrome.app_key);
        }
        self.layout();
        let a = self.card_area(self.selected);
        let v = self.viewport();
        if a[1] < v[1] {
            self.scroll_to(self.scroll + a[1] - v[1]);
        } else if a[3] > v[3] {
            self.scroll_to(self.scroll + a[3] - v[3]);
        }
    }
    unsafe fn layout(&mut self) {
        if self.app_mode {
            self.layout_app_tiles();
            return;
        }
        self.rows = self.groups.rows(&self.metadata(), self.view, self.density);
        let mut r = RECT::default();
        GetClientRect(self.window, &mut r);
        let v = self.viewport();
        let max = crate::model::scroll_limit(1, self.content_height(), v[3] - v[1]);
        self.scroll = self.scroll.clamp(0, max);
        let info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
            nMin: 0,
            nMax: (self.content_height() - 1).max(0),
            nPage: (v[3] - v[1]).max(0) as u32,
            nPos: self.scroll,
            ..Default::default()
        };
        SetScrollInfo(self.window, SB_VERT, &info, 1);
        let w = (r.right - self.px(20)).max(20);
        for (id, x, y, width, height) in [
            (SOURCE, self.px(10), 10, w, 220),
            (ADD, self.px(10), 42, (w - self.px(6)) / 2, 28),
            (
                REFRESH,
                self.px(16) + (w - self.px(6)) / 2,
                42,
                (w - self.px(6)) / 2,
                28,
            ),
            (AUTO, self.px(10), 76, w, 28),
            (VIEW, self.px(10), 144, (w - self.px(6)) / 2, 28),
            (
                GROUPS,
                self.px(16) + (w - self.px(6)) / 2,
                144,
                (w - self.px(6)) / 2,
                28,
            ),
            (RESTORE_ALL, self.px(10), 110, (w - self.px(6)) / 2, 28),
            (
                DIAGNOSTICS,
                self.px(16) + (w - self.px(6)) / 2,
                110,
                (w - self.px(6)) / 2,
                28,
            ),
        ] {
            MoveWindow(self.control(id), x, self.px(y), width, self.px(height), 1);
        }
        for (i, p) in self.previews.iter().enumerate() {
            let mut area = self.card_area(i);
            let a = area;
            p.chrome.layout(
                [
                    a[2] - self.px(80),
                    a[1] + self.px(38),
                    a[2] - self.px(8),
                    a[1] + self.px(64),
                ],
                self.viewport(),
            );
            p.chrome.menu.layout(
                [
                    a[2] - self.px(34),
                    a[1] + self.px(6),
                    a[2] - self.px(8),
                    a[1] + self.px(32),
                ],
                self.viewport(),
            );
            area[1] += self.px(72);
            p.thumbnail.layout(
                area,
                if p.parking.is_some() || !self.density.has_preview() {
                    [0; 4]
                } else {
                    self.viewport()
                },
            );
        }
        self.layout_sections();
        self.sync_diagnostics();
        InvalidateRect(self.window, null(), 0);
    }
    unsafe fn toggle_app_section(&mut self, key: String) {
        if !self.groups.collapsed_apps.remove(&key) {
            self.groups.collapsed_apps.insert(key);
        }
        self.layout();
    }
    unsafe fn layout_sections(&mut self) {
        self.group_controls
            .retain(|id, _| self.groups.group(*id).is_ok());
        let app_keys = self
            .previews
            .iter()
            .map(|p| p.chrome.app_key.clone())
            .collect::<std::collections::HashSet<_>>();
        self.app_controls.retain(|key, _| app_keys.contains(key));
        let headers = self
            .rows
            .iter()
            .filter(|r| !matches!(r.kind, crate::groups::Kind::Window(_)))
            .map(|r| (r.kind.clone(), self.row_area(r)))
            .collect::<Vec<_>>();
        for (id, g) in &self.group_controls {
            if !headers
                .iter()
                .any(|(kind, _)| *kind == crate::groups::Kind::Group(*id))
            {
                g.hide();
            }
        }
        for (key, b) in &self.app_controls {
            if !headers
                .iter()
                .any(|(kind, _)| *kind == crate::groups::Kind::Application(key.clone()))
            {
                b.hide();
            }
        }
        for (kind, a) in headers {
            match kind {
                crate::groups::Kind::Group(id) => {
                    if !self.group_controls.contains_key(&id) {
                        match crate::sections::Group::new(self.window, self.font) {
                            Ok(c) => {
                                self.group_controls.insert(id, c);
                            }
                            Err(e) => {
                                self.notice = e;
                                continue;
                            }
                        }
                    }
                    let Ok(g) = self.groups.group(id) else {
                        continue;
                    };
                    let count = self
                        .previews
                        .iter()
                        .filter(|p| self.groups.of(p.source.handle) == Some(id))
                        .count();
                    let c = &self.group_controls[&id];
                    EnableWindow(c.activate.handle, (count > 0).into());
                    EnableWindow(c.park.handle, (count > 0).into());
                    c.toggle.label(&format!(
                        "{} {} · {}{}",
                        if g.collapsed { "▸" } else { "▾" },
                        g.name,
                        count,
                        if self.active_group == Some(id) {
                            " · Active"
                        } else {
                            ""
                        }
                    ));
                    let v = self.viewport();
                    c.toggle
                        .layout([a[0], a[1] + self.px(4), a[2], a[1] + self.px(32)], v);
                    c.activate.layout(
                        [
                            a[0],
                            a[1] + self.px(38),
                            a[0] + self.px(100),
                            a[1] + self.px(66),
                        ],
                        v,
                    );
                    c.park.layout(
                        [
                            a[0] + self.px(106),
                            a[1] + self.px(38),
                            a[0] + self.px(214),
                            a[1] + self.px(66),
                        ],
                        v,
                    );
                    c.menu.layout(
                        [
                            a[2] - self.px(32),
                            a[1] + self.px(38),
                            a[2],
                            a[1] + self.px(66),
                        ],
                        v,
                    );
                }
                crate::groups::Kind::Application(key) => {
                    if !self.app_controls.contains_key(&key) {
                        match crate::sections::Button::new(self.window, APP_TOGGLE, "", self.font) {
                            Ok(b) => {
                                self.app_controls.insert(key.clone(), b);
                            }
                            Err(e) => {
                                self.notice = e;
                                continue;
                            }
                        }
                    }
                    let members = self
                        .previews
                        .iter()
                        .filter(|p| {
                            p.chrome.app_key == key && self.groups.of(p.source.handle).is_none()
                        })
                        .collect::<Vec<_>>();
                    let name = members
                        .first()
                        .map(|p| p.chrome.app_name.as_str())
                        .unwrap_or("Application");
                    let c = &self.app_controls[&key];
                    c.label(&format!(
                        "{} {} · {} window{}",
                        if self.groups.collapsed_apps.contains(&key) {
                            "▸"
                        } else {
                            "▾"
                        },
                        name,
                        members.len(),
                        if members.len() == 1 { "" } else { "s" }
                    ));
                    c.layout(
                        [
                            a[0] + self.px(38),
                            a[1] + self.px(4),
                            a[2],
                            a[3] - self.px(6),
                        ],
                        self.viewport(),
                    );
                }
                _ => {}
            }
        }
    }
    unsafe fn command(&mut self, id: usize, notification: u32) {
        if let Some(change) = self.setting_command(id, notification) {
            self.run_setting(change);
            return;
        }
        let result = match id {
            REPAIR_DOCK => self.repair_dock(),
            VIEW_DESKTOP => self.toggle_desktop_view(),
            DIAGNOSTICS => {
                self.sync_diagnostics();
                if let Some(d) = &self.diagnostics {
                    d.show();
                }
                Ok(())
            }
            REFRESH => {
                self.refresh_windows();
                self.refresh_monitors();
                Ok(())
            }
            AUTO => {
                if self.tracking.control_pauses(self.wake_refresh.pending()) {
                    self.pause_enrollment();
                    Ok(())
                } else {
                    self.start_enrollment()
                }
            }
            ADD => {
                let i = SendMessageW(self.control(SOURCE), CB_GETCURSEL, 0, 0) as usize;
                if let Some(c) = self.candidates.get(i).cloned() {
                    self.add_source(c, false)
                } else {
                    Err("Select a source window first".into())
                }
            }
            APPLY => {
                let mode = SendMessageW(self.control(MODE), CB_GETCURSEL, 0, 0) as usize;
                if mode == 2 {
                    if let Some(p) = self.previews.get(self.selected) {
                        self.ignore_minimize.insert(p.source.handle, Instant::now());
                    }
                }
                if let Some(p) = self.previews.get_mut(self.selected) {
                    self.parking_checks.remove(&p.source.handle);
                    let was_presented = p.presented;
                    p.parking = None;
                    p.presented = mode == 0;
                    if self.active == Some(p.source.handle) {
                        self.active = None;
                    }
                    let result = if mode == 0 {
                        self.session
                            .managed(p.source.handle)
                            .and_then(|saved| platform::reveal(&saved))
                    } else if !self.hotkey {
                        Err("Emergency hotkey unavailable; placement disabled".into())
                    } else if mode == 1 {
                        let parked = if was_presented {
                            self.session
                                .managed(p.source.handle)
                                .and_then(|identity| {
                                    platform::working_snapshot(
                                        platform::hwnd(p.source.handle),
                                        &identity.property,
                                        p.latest_placement.as_ref(),
                                    )
                                })
                                .and_then(|mut latest| {
                                    if latest.frame.is_none() {
                                        latest.frame =
                                            p.latest_placement.as_ref().and_then(|w| w.frame);
                                    }
                                    crate::model::before_minimize(&mut latest);
                                    p.latest_placement = Some(latest);
                                    self.session.park_with_layout(
                                        platform::hwnd(p.source.handle),
                                        p.latest_placement.as_ref(),
                                    )
                                })
                        } else {
                            self.session.park_with_layout(
                                platform::hwnd(p.source.handle),
                                p.latest_placement.as_ref(),
                            )
                        };
                        match parked {
                            Ok(target) => {
                                self.parking_checks
                                    .insert(p.source.handle, PendingParking::verifying(target));
                                SetTimer(self.window, 3, 100, None);
                                Ok(())
                            }
                            Err(error) => Err(error),
                        }
                    } else {
                        self.session
                            .managed(p.source.handle)
                            .and_then(|_| self.session.apply(platform::hwnd(p.source.handle), mode))
                    };
                    if result.is_ok() {
                        p.state = [
                            "Available",
                            "Parking",
                            "Minimized (experiment)",
                            "Hidden (experiment)",
                        ]
                        .get(mode)
                        .unwrap_or(&"Unknown")
                        .to_string();
                    }
                    result
                } else {
                    Err("Add a preview first".into())
                }
            }
            REMOVE => self.remove_card(self.selected),
            RESTORE => self.activate_selected(),
            RESTORE_ALL => self.restore_all_and_stop(),
            _ => return,
        };
        self.update_font();
        self.notice = match result {
            Ok(()) if id == VIEW_DESKTOP => {
                if self.active_custom.is_some() || self.previews.iter().any(|p| p.presented) {
                    "Previous workspace restored"
                } else {
                    "Managed windows parked; group membership and layouts preserved"
                }
                .into()
            }
            Ok(()) => "Ready. Click an app tile to open its windows.".into(),
            Err(e) => e,
        };
        self.layout();
        self.sync_settings();
    }
    unsafe fn remove_card(&mut self, index: usize) -> Result<(), String> {
        self.cancel_peek();
        if index >= self.previews.len() {
            return Err("Select a window first".into());
        }
        self.remember_presented()?;
        self.selected = index;
        let removed = self.previews[index].source.handle;
        let session = &mut self.session;
        crate::model::remove_preview(&mut self.previews, &mut self.selected, |p| {
            session.finish(p.source.handle, p.latest_placement.as_ref())
        })?;
        self.groups.unassign(removed);
        self.custom_groups.forget(removed);
        self.save_preferences();
        if self.active == Some(removed) {
            self.active = None;
        }
        Ok(())
    }
    unsafe fn sync_diagnostics(&self) {
        if let Some(d) = &self.diagnostics {
            let selected = self
                .previews
                .get(self.selected)
                .map(|p| {
                    format!(
                        "Selected: {}\n{} · {}",
                        p.source.title, p.chrome.app_name, p.state
                    )
                })
                .unwrap_or_else(|| "No window selected".into());
            let status = self
                .previews
                .get(self.selected)
                .map(|p| {
                    format!(
                        "{}\n{}",
                        self.notice,
                        if self.density.has_preview() {
                            p.thumbnail.status()
                        } else {
                            "Previews hidden (Titles only)".into()
                        }
                    )
                })
                .unwrap_or_else(|| self.notice.clone());
            let status = format!("{status}\n{}", self.session.activation_report);
            let geometry = self
                .previews
                .get(self.selected)
                .and_then(|p| {
                    let mut r = RECT::default();
                    if GetWindowRect(platform::hwnd(p.source.handle), &mut r) == 0 {
                        return None;
                    }
                    let saved = p.latest_placement.as_ref().and_then(|w| w.frame);
                    Some(match saved {
                        Some(s) => format!(
                            "\nOuter size: {}×{}; saved: {}×{}",
                            r.right - r.left,
                            r.bottom - r.top,
                            s[2] - s[0],
                            s[3] - s[1]
                        ),
                        None => format!(
                            "\nOuter size: {}×{}; saved: unavailable",
                            r.right - r.left,
                            r.bottom - r.top
                        ),
                    })
                })
                .unwrap_or_default();
            d.update(
                &format!("{}{geometry}", self.metrics),
                &format!("{}\n{status}", self.visuals.status()),
                &selected,
            );
        }
    }
    unsafe fn place_dock(&mut self) -> Result<(), String> {
        let mut r = RECT::default();
        GetWindowRect(self.window, &mut r);
        let edge = self.panel.target.pixels(self.scale);
        let width = if self.auto_hide.hidden {
            1
        } else if self.auto_hide.enabled && !self.resizing_sidebar {
            self.px(self.expanded_width)
        } else {
            (r.right - r.left).max(self.px(crate::sidebar_layout::RAIL_WIDTH))
        };
        let monitor = MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST);
        let before = platform::work_area(monitor);
        let layouts = self.prepare_layout_reflow(monitor);
        if let Some(dock) = &mut self.dock {
            dock.place(
                MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST),
                width,
                self.auto_hide.enabled.then_some(edge),
                self.panel.side,
            )?;
        }
        if let (Some(before), Some(after)) = (before, platform::work_area(monitor)) {
            if before != after {
                self.reflow_layouts(layouts, before, after);
                if !self.resizing_sidebar {
                    self.save_preferences();
                }
            }
        }
        Ok(())
    }
    unsafe fn queue_minimize(&mut self, handle: u64, event_time: u32) {
        if self.user_excluded(handle) {
            return;
        }
        if !self.tracking.accepts_minimize(
            event_time,
            self.ignore_minimize.get(&handle).map(|t| t.elapsed()),
        ) {
            return;
        }
        if self
            .previews
            .iter()
            .any(|p| p.source.handle == handle && p.presented)
        {
            self.minimize_handoff
                .started(event_time, focus_ui::input_time());
            self.cancel_foreground_retry();
        }
        if self.pending_minimize.len() < crate::model::MAX_MANAGED
            && !self.pending_minimize.iter().any(|p| p.0 == handle)
        {
            self.minimize_groups.remove(&handle);
            if let Some(id) = self.active_custom {
                if self.custom_groups.group(id).is_ok_and(|g| {
                    g.entries
                        .iter()
                        .any(|e| e.layout.hwnd == handle && custom_ui::marker_matches(e))
                }) {
                    self.minimize_groups.insert(handle, id);
                }
            }
            self.pending_minimize.push((handle, Instant::now()));
            SetTimer(self.window, 3, 100, None);
        }
    }
    unsafe fn progress_parking(&mut self) {
        let mut refresh = false;
        for i in 0..self.previews.len() {
            if self.previews[i].parking.is_none() {
                continue;
            }
            let handle = self.previews[i].source.handle;
            let observed = self.session.managed(handle).and_then(|_| {
                platform::parking_observation(
                    platform::hwnd(handle),
                    self.previews[i].parking.as_ref().and_then(|p| p.target),
                )
            });
            let result = (|| -> Result<(), String> {
                let (normal, offscreen, bounds) = observed?;
                let pending = self.previews[i].parking.as_mut().unwrap();
                let step =
                    pending
                        .progress
                        .poll(pending.deadline.elapsed(), normal, offscreen, bounds);
                match step {
                    crate::parking::Step::Wait => {}
                    crate::parking::Step::Park => {
                        let latest = self.previews[i].latest_placement.clone();
                        let target = self
                            .session
                            .park_with_layout(platform::hwnd(handle), latest.as_ref())?;
                        self.previews[i].parking.as_mut().unwrap().target = Some(target);
                        self.previews[i].state = "Parking".into();
                        refresh = true;
                    }
                    crate::parking::Step::Correct => {
                        let target = self.previews[i]
                            .parking
                            .as_ref()
                            .and_then(|p| p.target)
                            .ok_or("Missing parking target")?;
                        self.session.correct_parking(handle, target)?;
                    }
                    crate::parking::Step::Attach => {
                        let renderer =
                            Renderer::create(self.backend, self.window, platform::hwnd(handle))?;
                        self.previews[i].thumbnail = renderer;
                        self.previews[i].parking = None;
                        self.previews[i].state = "Parked".into();
                        self.notice = "Window parked; preview ready.".into();
                        refresh = true;
                    }
                    crate::parking::Step::Timeout => {
                        return Err(
                            "Source did not finish restoring/parking within 3 seconds".into()
                        )
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                self.previews[i].parking = None;
                let rollback = self
                    .session
                    .finish(handle, self.previews[i].latest_placement.as_ref());
                self.previews[i].state = if rollback.is_ok() {
                    "Restored after enrollment failed"
                } else {
                    "Recovery needed"
                }
                .into();
                self.notice = match rollback {
                    Ok(()) => format!("Enrollment stopped: {error}"),
                    Err(e) => format!("{error}; restore failed: {e}"),
                };
                refresh = true;
            }
        }
        if refresh {
            if let Err(error) = self.sync_app_memberships() {
                self.notice = error;
            }
            self.layout();
        }
    }
    unsafe fn process_minimize(&mut self) {
        self.progress_parking();
        self.verify_parked_sources();
        let pending = std::mem::take(&mut self.pending_minimize);
        for (handle, started) in pending {
            if self.user_excluded(handle) {
                self.minimize_groups.remove(&handle);
                continue;
            }
            let h = platform::hwnd(handle);
            if IsWindow(h) == 0 {
                self.minimize_groups.remove(&handle);
                continue;
            }
            if IsIconic(h) == 0 {
                if started.elapsed().as_secs_f64() < 1.0 {
                    self.pending_minimize.push((handle, started));
                } else {
                    self.minimize_groups.remove(&handle);
                }
                continue;
            }
            let removing_from_group = self.minimize_groups.contains_key(&handle);
            let previous_scroll = self.scroll;
            let result =
                if let Some(index) = self.previews.iter().position(|p| p.source.handle == handle) {
                    match self.session.managed(handle) {
                        Err(e) => Err(e),
                        Ok(original) => {
                            let observed = self.tracking.source().and_then(|w| w.geometry(h));
                            if self.previews[index].presented {
                                match platform::working_snapshot(
                                    h,
                                    &original.property,
                                    self.previews[index].latest_placement.as_ref(),
                                ) {
                                    Ok(mut latest) => {
                                        if let Some(o) = &observed {
                                            o.apply_to(&mut latest);
                                        }
                                        if latest.frame.is_none() {
                                            latest.frame = self.previews[index]
                                                .latest_placement
                                                .as_ref()
                                                .and_then(|w| w.frame);
                                        }
                                        crate::model::before_minimize(&mut latest);
                                        self.previews[index].latest_placement = Some(latest);
                                    }
                                    Err(e) => {
                                        self.notice = e;
                                        continue;
                                    }
                                }
                            }
                            if let Err(e) = self.capture_app_window(handle) {
                                self.notice = e;
                            }
                            let result = self.session.begin_minimized_parking(h, observed.as_ref());
                            if result.is_ok() {
                                self.previews[index].presented = false;
                                self.previews[index].parking = Some(PendingParking::new());
                                self.previews[index].state = "Preparing preview".into();
                                if self.active == Some(handle) {
                                    self.active = None;
                                }
                                self.selected = index;
                                if !removing_from_group {
                                    self.reveal_selected();
                                }
                            }
                            result
                        }
                    }
                } else if let Some(c) = self.allowed_candidate(h) {
                    self.add_source(c, true)
                } else {
                    continue;
                };
            if result.is_ok() {
                self.remove_minimized_membership(handle);
                self.save_preferences();
            } else {
                self.minimize_groups.remove(&handle);
            }
            if removing_from_group {
                self.scroll = previous_scroll;
            }
            self.notice = match result {
                Ok(()) => "Preparing minimized window for the sidebar.".into(),
                Err(e) => e,
            };
            self.layout();
        }
        if self.pending_minimize.is_empty()
            && self.parking_checks.is_empty()
            && !self.previews.iter().any(|p| p.parking.is_some())
        {
            KillTimer(self.window, 3);
        }
    }
    unsafe fn switch_backend(&mut self) -> Result<(), String> {
        self.cancel_peek();
        let next = if SendMessageW(self.control(BACKEND), CB_GETCURSEL, 0, 0) == 1 {
            Backend::Wgc
        } else {
            Backend::Dwm
        };
        if next == self.backend {
            return Ok(());
        }
        let replacements: Result<Vec<_>, _> = self
            .previews
            .iter()
            .map(|p| Renderer::create(next, self.window, platform::hwnd(p.source.handle)))
            .collect();
        match replacements {
            Ok(renderers) => {
                for (p, renderer) in self.previews.iter_mut().zip(renderers) {
                    p.thumbnail = renderer;
                }
                self.backend = next;
                self.mini_order.clear();
                self.custom_renderers.clear();
                if next == Backend::Wgc && self.density.has_preview() {
                    SetTimer(self.window, 2, 100, None);
                } else {
                    KillTimer(self.window, 2);
                }
                Ok(())
            }
            Err(error) => {
                SendMessageW(
                    self.control(BACKEND),
                    CB_SETCURSEL,
                    usize::from(self.backend == Backend::Wgc),
                    0,
                );
                Err(error)
            }
        }
    }
    unsafe fn capture_tick(&self) {
        if self.backend == Backend::Wgc && self.density.has_preview() && IsIconic(self.window) == 0
        {
            if self.app_mode {
                InvalidateRect(self.window, null(), 0);
                return;
            }
            for i in 0..self.previews.len() {
                let a = self.card_area(i);
                let v = self.viewport();
                if a[3] <= v[1] || a[1] >= v[3] {
                    continue;
                }
                let r = RECT {
                    left: a[0],
                    top: a[1],
                    right: a[2],
                    bottom: a[3],
                };
                InvalidateRect(self.window, &r, 0);
            }
        }
    }
    unsafe fn remember_presented(&mut self) -> Result<(), String> {
        for p in self.previews.iter_mut().filter(|p| p.presented) {
            if let Some(identity) = &p.identity {
                if platform::same_window(identity) {
                    p.latest_placement = Some(platform::working_snapshot(
                        platform::hwnd(p.source.handle),
                        &identity.property,
                        p.latest_placement.as_ref(),
                    )?);
                }
            }
        }
        Ok(())
    }
    unsafe fn finish_all(&mut self) -> Result<(), String> {
        self.parking_checks.clear();
        let _ = self.capture_app_layouts();
        // Recovery must remain available even if a group snapshot cannot be saved.
        let _ = self.leave_custom(None);
        self.remember_presented()?;
        let mut errors = Vec::new();
        for p in &self.previews {
            if let Err(error) = self
                .session
                .finish(p.source.handle, p.latest_placement.as_ref())
            {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
    unsafe fn show_error(&mut self, error: String) {
        self.notice = error;
        self.layout();
    }
    unsafe fn activate_selected(&mut self) -> Result<(), String> {
        let target = self
            .previews
            .get(self.selected)
            .ok_or("Add a window first")?
            .source
            .handle;
        if self.app_mode {
            let key = self.previews[self.selected].chrome.app_key.clone();
            return self.activate_app(&key, Some(target));
        }
        if let Some(id) = self.groups.of(target) {
            self.activate_group(id, Some(target))
        } else {
            self.activate_stage(&[target], Some(target), None)
        }
    }
    unsafe fn members(&self, id: crate::groups::Id) -> Vec<u64> {
        self.previews
            .iter()
            .filter(|p| self.groups.of(p.source.handle) == Some(id))
            .map(|p| p.source.handle)
            .collect()
    }
    unsafe fn activate_group(
        &mut self,
        id: crate::groups::Id,
        requested: Option<u64>,
    ) -> Result<(), String> {
        let members = self.members(id);
        if members.is_empty() {
            return Err("This group has no windows yet; use a card's menu to add one".into());
        }
        let focus = requested
            .filter(|h| members.contains(h))
            .or(self
                .groups
                .group(id)?
                .last_focus
                .filter(|h| members.contains(h)))
            .unwrap_or(members[0]);
        self.activate_stage(&members, Some(focus), Some(id))
    }
    unsafe fn activate_stage(
        &mut self,
        targets: &[u64],
        focus: Option<u64>,
        group: Option<crate::groups::Id>,
    ) -> Result<(), String> {
        if !self.hotkey {
            return Err("Emergency hotkey unavailable; switching disabled".into());
        }
        for h in targets {
            self.require_allowed(*h)?;
            self.session.managed(*h)?;
        }
        self.leave_custom(None)?;
        for p in &mut self.previews {
            if targets.contains(&p.source.handle) {
                p.parking = None;
            }
        }
        let mut shown = self
            .previews
            .iter()
            .filter(|p| p.presented && !self.excluded_apps.contains(&p.chrome.app_key))
            .map(|p| p.source.handle)
            .collect::<Vec<_>>();
        let session = &mut self.session;
        let previews = &mut self.previews;
        let checks = &mut self.parking_checks;
        let window = self.window;
        let result = crate::sidebar::transition(
            &mut shown,
            &mut self.active,
            targets,
            focus,
            |action, handle| {
                let original = session.managed(handle)?;
                let p = previews
                    .iter_mut()
                    .find(|p| p.source.handle == handle)
                    .ok_or("Managed card no longer exists")?;
                match action {
                    crate::sidebar::Action::Park => {
                        let mut latest = platform::working_snapshot(
                            platform::hwnd(handle),
                            &original.property,
                            p.latest_placement.as_ref(),
                        )?;
                        crate::model::before_minimize(&mut latest);
                        p.latest_placement = Some(latest);
                        p.parking = None;
                        let target = session.park_with_layout(
                            platform::hwnd(handle),
                            p.latest_placement.as_ref(),
                        )?;
                        checks.insert(handle, PendingParking::verifying(target));
                        SetTimer(window, 3, 100, None);
                        p.state = "Parking".into();
                    }
                    crate::sidebar::Action::Show => {
                        session.show(handle, p.latest_placement.as_ref())?;
                        p.state = "Shown".into();
                    }
                    crate::sidebar::Action::Focus => {
                        session.focus(handle)?;
                        p.state = "Active".into();
                    }
                }
                Ok(())
            },
        );
        for p in &mut self.previews {
            p.presented = shown.contains(&p.source.handle);
            if p.presented && Some(p.source.handle) != self.active {
                p.state = "Shown".into();
            }
        }
        if result.is_ok() {
            self.active_group = group;
            if let (Some(id), Some(h)) = (group, focus) {
                self.groups.group_mut(id)?.last_focus = Some(h);
            }
        }
        result
    }
    unsafe fn park_group(&mut self, id: crate::groups::Id) -> Result<(), String> {
        self.groups.group(id)?;
        let keep = self
            .previews
            .iter()
            .filter(|p| p.presented && self.groups.of(p.source.handle) != Some(id))
            .map(|p| p.source.handle)
            .collect::<Vec<_>>();
        let active_group = self.active_group.filter(|g| *g != id);
        self.activate_stage(&keep, None, active_group)
    }
    unsafe fn tick(&mut self) {
        self.tick_updates();
        if IsWindow(self.window) == 0 {
            return;
        }
        self.sync_settings();
        self.ignore_minimize
            .retain(|_, t| t.elapsed().as_secs_f64() < 1.5);
        let previous_count = self.previews.len();
        self.session.pulse();
        if !self.session.healthy() {
            self.block_tracking();
        }
        self.check_dock();
        // Parking keeps WS_VISIBLE. App-hidden windows (including close-to-tray)
        // retire through normal cleanup, never be revealed by cached previews.
        if self.benchmark.is_none() && self.session.healthy() {
            let hidden = self
                .previews
                .iter()
                .filter(|p| {
                    p.identity.as_ref().is_some_and(platform::same_window)
                        && platform::app_hidden(platform::hwnd(p.source.handle))
                })
                .map(|p| (p.source.handle, p.latest_placement.clone()))
                .collect::<Vec<_>>();
            for (handle, latest) in hidden {
                match self.session.finish(handle, latest.as_ref()) {
                    Ok(()) => {
                        self.previews.retain(|p| p.source.handle != handle);
                        self.pending_minimize.retain(|p| p.0 != handle);
                        self.parking_checks.remove(&handle);
                        self.minimize_groups.remove(&handle);
                    }
                    Err(error) => {
                        self.notice = format!("Hidden window cleanup remains pending: {error}")
                    }
                }
            }
        }
        self.previews.retain(|p| {
            if self.benchmark.is_some() {
                IsWindow(platform::hwnd(p.source.handle)) != 0
            } else {
                p.identity
                    .as_ref()
                    .map(platform::same_window)
                    .unwrap_or_else(|| IsWindow(platform::hwnd(p.source.handle)) != 0)
            }
        });
        if self
            .active
            .is_some_and(|h| !self.previews.iter().any(|p| p.source.handle == h))
        {
            self.active = None;
        }
        self.groups
            .prune(&self.previews.iter().map(|p| p.source.handle).collect());
        if self.active_group.is_some_and(|g| {
            !self
                .previews
                .iter()
                .any(|p| p.presented && self.groups.of(p.source.handle) == Some(g))
        }) {
            self.active_group = None;
            self.layout();
        }
        let foreground = GetForegroundWindow() as usize as u64;
        if let Some(p) = self
            .previews
            .iter()
            .find(|p| p.presented && p.source.handle == foreground)
        {
            let key = p.chrome.app_key.clone();
            if p.custom_scope.is_none() {
                self.app_focus.insert(key.clone(), foreground);
            }
            if !self.active_app.as_ref().is_some_and(|key| {
                crate::custom_groups::id(key).is_some() && self.tile_contains(key, foreground)
            }) {
                self.active_app = Some(key);
            }
        }
        if self
            .previews
            .iter()
            .any(|p| p.source.handle == foreground && p.presented)
        {
            if self.active != Some(foreground) {
                self.active = Some(foreground);
                self.active_group = self.groups.of(foreground);
                self.layout();
            }
            if let Some(id) = self.groups.of(foreground) {
                if let Ok(g) = self.groups.group_mut(id) {
                    g.last_focus = Some(foreground);
                }
            }
        }
        self.selected = self.selected.min(self.previews.len().saturating_sub(1));
        let own = GetCurrentProcess();
        let mut cpu = platform::times(own).map(|t| t.1).unwrap_or(0);
        let mut memory = platform::memory(own);
        if let Some(h) = &self.guard_handle {
            cpu += platform::times(h.0).map(|t| t.1).unwrap_or(0);
            memory += platform::memory(h.0);
        }
        let elapsed = self.last_sample.elapsed().as_secs_f64();
        let percent =
            cpu.saturating_sub(self.last_cpu) as f64 / 10_000_000. / elapsed.max(0.001) * 100.;
        self.peak_memory = self.peak_memory.max(memory);
        if let Some(start) = self.benchmark {
            if start.elapsed().as_secs() >= 5 && self.benchmark_sample.is_none() {
                self.benchmark_sample = Some((Instant::now(), cpu));
                if let Some(config) = &self.performance {
                    let _ = config.snapshot(
                        "steady.json",
                        Some(self.session.guard.id()),
                        self.performance_sources,
                        self.previews.iter().map(|p| p.thumbnail.status()).collect(),
                        Some(IsWindowVisible(self.window) != 0),
                    );
                }
            }
            if start.elapsed().as_secs() >= self.benchmark_seconds {
                if let Some((sample, initial_cpu)) = self.benchmark_sample {
                    let elapsed = sample.elapsed().as_secs_f64();
                    println!("BENCHMARK({} previews): app + guard CPU {:.4}% of one core over {:.1}s; peak working set {:.2} MiB",self.previews.len(),cpu.saturating_sub(initial_cpu) as f64/10_000_000./elapsed*100.,elapsed,self.peak_memory as f64/1048576.);
                }
                if let Some(config) = &self.performance {
                    let _ = config.snapshot(
                        "finished.json",
                        Some(self.session.guard.id()),
                        self.performance_sources,
                        self.previews.iter().map(|p| p.thumbnail.status()).collect(),
                        Some(IsWindowVisible(self.window) != 0),
                    );
                }
                PostMessageW(self.window, WM_CLOSE, 0, 0);
            }
        }
        self.last_cpu = cpu;
        self.last_sample = Instant::now();
        for i in 0..self.previews.len() {
            let a = self.card_area(i);
            let v = self.viewport();
            if a[3] > v[1] && a[1] < v[3] {
                let title = platform::title(platform::hwnd(self.previews[i].source.handle));
                if !title.is_empty() && title != self.previews[i].source.title {
                    self.previews[i].source.title = title;
                    let r = RECT {
                        left: a[0],
                        top: a[1].max(v[1]),
                        right: a[2],
                        bottom: (a[1] + self.px(72)).min(v[3]),
                    };
                    if r.bottom > r.top {
                        InvalidateRect(self.window, &r, 0);
                    }
                }
            }
        }
        self.metrics = format!(
            "App + guard: {percent:.2}% CPU | {:.1} MiB\nDWM/source GPU use: see Task Manager.",
            memory as f64 / 1048576.
        );
        if self.previews.len() != previous_count {
            self.layout();
        } else {
            let strip = RECT {
                left: 0,
                top: self.px(if self.app_mode { 0 } else { 178 }),
                right: self.px(2000),
                bottom: self.px(if self.app_mode {
                    self.sidebar_metrics().header
                } else {
                    230
                }),
            };
            InvalidateRect(self.window, &strip, 0);
        }
        self.sync_diagnostics();
        self.sync_overview();
        self.refresh_sidebar_hover();
        self.update_desktop_button();
    }
    unsafe fn paint(&self) {
        if self.app_mode {
            self.paint_app_tiles();
            return;
        }
        let mut ps = std::mem::zeroed();
        let dc = BeginPaint(self.window, &mut ps);
        let mut r = RECT::default();
        GetClientRect(self.window, &mut r);
        FillRect(dc, &r, GetSysColorBrush(COLOR_WINDOW));
        SelectObject(dc, self.font);
        SetBkMode(dc, TRANSPARENT as i32);
        let draw = |text: &str, area: [i32; 4], flags: u32| {
            let text = wide(text);
            let mut r = RECT {
                left: area[0],
                top: area[1],
                right: area[2],
                bottom: area[3],
            };
            DrawTextW(
                dc,
                text.as_ptr(),
                (text.len() - 1) as i32,
                &mut r,
                flags | DT_NOPREFIX,
            );
        };
        draw(
            &self.notice,
            [
                self.px(10),
                self.px(180),
                r.right - self.px(10),
                self.px(204),
            ],
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw(
            &format!(
                "{} windows · {} · {}",
                self.previews.len(),
                if self.view == crate::groups::View::Applications {
                    "By app"
                } else {
                    "All"
                },
                self.density.label()
            ),
            [
                self.px(10),
                self.px(205),
                r.right - self.px(10),
                self.px(229),
            ],
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if self.rows.is_empty() {
            draw("Minimize an app to add it here, or use Add and park.\n\nClick a card to switch windows. Remove returns a window to your desktop without closing it.",[self.px(15),self.px(246),r.right-self.px(15),r.bottom],DT_WORDBREAK);
        }
        let saved_dc = SaveDC(dc);
        let clip = self.viewport();
        IntersectClipRect(dc, clip[0], clip[1], clip[2], clip[3]);
        for row in &self.rows {
            if let crate::groups::Kind::Application(key) = &row.kind {
                let a = self.row_area(row);
                if a[3] <= clip[1] || a[1] >= clip[3] {
                    continue;
                }
                if let Some(p) = self
                    .previews
                    .iter()
                    .find(|p| p.chrome.app_key == *key && self.groups.of(p.source.handle).is_none())
                {
                    p.chrome
                        .draw_icon(dc, a[0] + self.px(5), a[1] + self.px(10), self.px(24));
                }
            }
        }
        for (i, p) in self.previews.iter().enumerate() {
            let a = self.card_area(i);
            if ps.rcPaint.bottom <= a[1] || ps.rcPaint.top >= a[3] {
                continue;
            }
            let color = if self.active == Some(p.source.handle) {
                COLOR_HIGHLIGHT
            } else {
                COLOR_WINDOWFRAME
            };
            let border = RECT {
                left: a[0],
                top: a[1],
                right: a[2],
                bottom: a[3],
            };
            FrameRect(dc, &border, GetSysColorBrush(color));
            let active = self.active == Some(p.source.handle);
            let header = RECT {
                left: a[0] + 1,
                top: a[1] + 1,
                right: a[2] - 1,
                bottom: (a[1] + self.px(70)).min(a[3] - 1),
            };
            FillRect(
                dc,
                &header,
                GetSysColorBrush(if active {
                    COLOR_HIGHLIGHT
                } else {
                    COLOR_BTNFACE
                }),
            );
            SetTextColor(
                dc,
                GetSysColor(if active {
                    COLOR_HIGHLIGHTTEXT
                } else {
                    COLOR_BTNTEXT
                }),
            );
            p.chrome
                .draw_icon(dc, a[0] + self.px(10), a[1] + self.px(8), self.px(26));
            SelectObject(dc, self.bold_font);
            draw(
                &p.source.title,
                [
                    a[0] + self.px(46),
                    a[1] + self.px(6),
                    a[2] - self.px(40),
                    a[1] + self.px(32),
                ],
                DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
            );
            SelectObject(dc, self.font);
            draw(
                &format!(
                    "{} · {}",
                    if active { "Active" } else { &p.state },
                    p.chrome.app_name
                ),
                [
                    a[0] + self.px(10),
                    a[1] + self.px(38),
                    a[2] - self.px(86),
                    a[1] + self.px(64),
                ],
                DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
            );
            SetTextColor(dc, GetSysColor(COLOR_WINDOWTEXT));
            if !self.density.has_preview() {
                // Titles-only keeps native actions but releases preview rendering.
            } else if p.parking.is_some() {
                draw(
                    "Preparing preview…",
                    [
                        a[0] + self.px(10),
                        a[1] + self.px(80),
                        a[2] - self.px(10),
                        a[3],
                    ],
                    DT_WORDBREAK,
                );
            } else {
                p.thumbnail
                    .paint(dc, [a[0] + 2, a[1] + self.px(72), a[2] - 2, a[3] - 2]);
            }
        }
        RestoreDC(dc, saved_dc);
        EndPaint(self.window, &ps);
    }
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(result) = crate::appearance::handle(h, msg, w, l) {
        return result;
    }
    if msg == WM_NCCREATE {
        let create = &*(l as *const CREATESTRUCTW);
        SetWindowLongPtrW(h, GWLP_USERDATA, create.lpCreateParams as isize);
        (*(create.lpCreateParams as *const RefCell<App>))
            .borrow_mut()
            .window = h;
    }
    if msg == WM_NCCALCSIZE {
        // Borderless client; resizing is handled by explicit edge hit testing.
        if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VSCROLL != 0 && !panel_hidden(h) {
            let rect = &mut *(l as *mut RECT);
            rect.right -= GetSystemMetricsForDpi(SM_CXVSCROLL, GetDpiForWindow(h).max(96));
        }
        return 0;
    }
    if msg == WM_ENTERMENULOOP {
        SetPropW(
            h,
            windows_sys::core::w!("StageManager.MenuOpen"),
            1usize as HANDLE,
        );
    }
    if msg == WM_EXITMENULOOP {
        RemovePropW(h, windows_sys::core::w!("StageManager.MenuOpen"));
    }
    if msg == WM_NCHITTEST {
        if panel_hidden(h) {
            return HTCLIENT as isize;
        }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        let x = (l as u16) as i16 as i32;
        let y = ((l >> 16) as u16) as i16 as i32;
        let edge = (6. * GetDpiForWindow(h).max(96) as f64 / 96.).round() as i32;
        let side = crate::panel_geometry::Side::from_window(h);
        return if side.resize_hit([r.left, r.top, r.right, r.bottom], x, y, edge) {
            if side == crate::panel_geometry::Side::Right {
                HTLEFT as isize
            } else {
                HTRIGHT as isize
            }
        } else if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VSCROLL != 0
            && x >= r.right - GetSystemMetricsForDpi(SM_CXVSCROLL, GetDpiForWindow(h).max(96))
        {
            HTVSCROLL as isize
        } else {
            HTCLIENT as isize
        };
    }
    if msg == WM_GETMINMAXINFO {
        let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            let dpi = GetDpiForWindow(h).max(96) as f64 / 96.;
            let limits = &mut *(l as *mut MINMAXINFO);
            limits.ptMinTrackSize.x = if panel_hidden(h) {
                1
            } else {
                (crate::sidebar_layout::RAIL_WIDTH as f64 * dpi).round() as i32
            }
            .min(info.rcWork.right - info.rcWork.left);
            limits.ptMinTrackSize.y =
                ((452. * dpi) as i32).min(info.rcWork.bottom - info.rcWork.top);
        }
        return 0;
    }
    // Destruction messages can arrive synchronously while another handler borrows App.
    if msg == WM_DESTROY {
        KillTimer(h, 1);
        KillTimer(h, 2);
        KillTimer(h, 3);
        KillTimer(h, 4);
        KillTimer(h, 5);
        KillTimer(h, 6);
        KillTimer(h, tracking_ui::TIMER);
        KillTimer(h, focus_ui::TIMER);
        KillTimer(h, activation_ui::TIMER);
        UnregisterHotKey(h, HOTKEY);
        UnregisterHotKey(h, SHOW_PANEL_HOTKEY);
        PostQuitMessage(0);
        return 0;
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        return DefWindowProcW(h, msg, w, l);
    }
    let shell_message = crate::dock::shell_restarted_message();
    if shell_message != 0 && msg == shell_message {
        let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<App>;
        if !ptr.is_null() {
            if let Ok(mut app) = (*ptr).try_borrow_mut() {
                if app.dock.is_some() {
                    if let Err(e) = app.repair_dock() {
                        app.notice = e;
                    }
                }
            } else {
                PostMessageW(h, msg, w, l);
            }
        }
        return 0;
    }
    if msg == WM_ACTIVATE || msg == WM_WINDOWPOSCHANGED {
        let mut data = windows_sys::Win32::UI::Shell::APPBARDATA {
            cbSize: std::mem::size_of::<windows_sys::Win32::UI::Shell::APPBARDATA>() as u32,
            hWnd: h,
            ..Default::default()
        };
        windows_sys::Win32::UI::Shell::SHAppBarMessage(
            if msg == WM_ACTIVATE {
                windows_sys::Win32::UI::Shell::ABM_ACTIVATE
            } else {
                windows_sys::Win32::UI::Shell::ABM_WINDOWPOSCHANGED
            },
            &mut data,
        );
    }
    // Windows may deactivate the flyout before delivering the queued button-down.
    // Snapshot at mouse activation too, without holding a borrow in DefWindowProc.
    if msg == WM_MOUSEACTIVATE {
        let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<App>;
        if !ptr.is_null() {
            if let Ok(mut app) = (*ptr).try_borrow_mut() {
                let visible = app
                    .overview
                    .as_ref()
                    .filter(|window| window.visible())
                    .map(|window| window.key());
                if (l >> 16) as u32 == WM_RBUTTONDOWN {
                    app.overview_context.capture(visible);
                } else {
                    app.overview_context.clear();
                }
            }
        }
    }
    if msg == WM_SETCURSOR && w as HWND != h {
        let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<App>;
        if !ptr.is_null() {
            if let Ok(mut a) = (*ptr).try_borrow_mut() {
                a.set_sidebar_hover(None);
            }
        }
    }
    // Do not hold an App borrow while DefWindowProc runs a modal move/resize loop.
    if !matches!(
        msg,
        WM_CREATE
            | WM_SIZE
            | WM_DPICHANGED
            | WM_DISPLAYCHANGE
            | WM_POWERBROADCAST
            | tracking_ui::MESSAGE
            | startup_ui::MESSAGE
            | crate::settings_window::MESSAGE
            | WM_COMMAND
            | WM_TIMER
            | WM_HOTKEY
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_CAPTURECHANGED
            | WM_CANCELMODE
            | WM_KEYDOWN
            | crate::sections::GROUP_DRAG_BEGIN
            | WM_LBUTTONDBLCLK
            | WM_PAINT
            | WM_CLOSE
            | WM_CONTEXTMENU
            | WM_VSCROLL
            | WM_MOUSEWHEEL
            | WM_MOUSEMOVE
            | WM_MOUSELEAVE
            | WM_ENTERSIZEMOVE
            | WM_EXITSIZEMOVE
            | crate::dock::MESSAGE
            | crate::window_events::MESSAGE
            | crate::window_events::FOREGROUND_MESSAGE
            | crate::spatial::EXCLUDE_APP_MESSAGE
            | crate::spatial::PREFS_CHANGED
            | crate::spatial::ACTION
            | crate::spatial::EDIT_GROUP_MEMBERS
            | custom_ui::MANAGE
            | custom_ui::ADD
            | custom_ui::REPLACE
    ) {
        return DefWindowProcW(h, msg, w, l);
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<App>;
    if ptr.is_null() {
        return DefWindowProcW(h, msg, w, l);
    }
    if msg == WM_TIMER && w == focus_ui::TIMER {
        if let Ok(mut app) = (*ptr).try_borrow_mut() {
            app.retry_foreground();
        }
        return 0;
    }
    if startup_ui::handle(ptr, h, msg, w) {
        return 0;
    }
    if update_ui::handle(ptr, h, msg, w) {
        return 0;
    }
    if settings_ui::handle(ptr, h, msg, w) {
        return 0;
    }
    if let Some(result) = tracking_ui::handle(ptr, h, msg, w, l) {
        return result;
    }
    if let Some(result) = group_drag_ui::handle(ptr, h, msg, w, l) {
        return result;
    }
    if exclusions_ui::handle(ptr, h, msg, w, l) {
        return 0;
    }
    if custom_ui::handle(ptr, h, msg, w, l) {
        return 0;
    }
    if msg == WM_COMMAND && w & 0xffff == BACKGROUND_COLOR {
        background_ui::edit(ptr, h);
        return 0;
    }
    if msg == WM_COMMAND && preview_size_ui::handles(w & 0xffff) {
        preview_size_ui::choose(ptr, h, w & 0xffff);
        return 0;
    }
    if msg == WM_COMMAND && w & 0xffff == TARGET_CUSTOM {
        auto_hide_ui::custom_target(ptr, h);
        return 0;
    }
    if msg == WM_COMMAND && w & 0xffff == SHOW_DESKTOP {
        if (w >> 16) as u32 == BN_CLICKED {
            request_show_desktop(ptr, h);
        }
        return 0;
    }
    if (msg == WM_COMMAND && w & 0xffff == DIAGNOSTICS) || msg == WM_CONTEXTMENU {
        if let Ok(mut a) = (*ptr).try_borrow_mut() {
            a.cancel_peek();
        }
    }
    if msg == WM_COMMAND && w & 0xffff == DIAGNOSTICS && l != 0 {
        let snapshot = (*ptr)
            .try_borrow()
            .map(|a| a.menu_snapshot())
            .unwrap_or_default();
        if (w >> 16) as u32 == BN_CLICKED {
            panel_menu::show(h, true, snapshot);
        }
        return 0;
    }
    if msg == WM_CONTEXTMENU && (*ptr).try_borrow().map(|a| a.app_mode).unwrap_or(false) {
        let blank = (*ptr)
            .try_borrow()
            .map(|a| {
                if w as HWND == a.control(DIAGNOSTICS) {
                    return true;
                }
                if l == -1 {
                    return w as HWND == h;
                }
                let mut p = POINT {
                    x: (l as u16) as i16 as i32,
                    y: ((l >> 16) as u16) as i16 as i32,
                };
                ScreenToClient(h, &mut p);
                w as HWND == h && a.tile_at(p.x, p.y).is_none()
            })
            .unwrap_or(false);
        if blank {
            let snapshot = (*ptr)
                .try_borrow()
                .map(|a| a.menu_snapshot())
                .unwrap_or_default();
            panel_menu::show(h, l == -1, snapshot);
            return 0;
        }
        if let Ok(mut a) = (*ptr).try_borrow_mut() {
            a.tile_context(w as HWND, l);
        }
        return 0;
    }
    if group_actions::handle(ptr, h, msg, w, l) {
        return 0;
    }
    // Win32 may synchronously reenter this procedure during a native call.
    let Ok(mut borrowed) = (*ptr).try_borrow_mut() else {
        if matches!(
            msg,
            crate::dock::MESSAGE
                | crate::spatial::ACTION
                | crate::window_events::MESSAGE
                | crate::window_events::FOREGROUND_MESSAGE
        ) {
            PostMessageW(h, msg, w, l);
            return 0;
        }
        return DefWindowProcW(h, msg, w, l);
    };
    let app = &mut *borrowed;
    match msg {
        WM_CREATE => match app.create_controls() {
            Ok(()) => 0,
            Err(e) => {
                app.notice = e;
                eprintln!("{}", app.notice);
                -1
            }
        },
        WM_SIZE => {
            if w == SIZE_MINIMIZED as usize && app.dock.is_some() {
                app.pause_enrollment();
                app.dock.take();
                app.notice =
                    "Sidebar minimized; use Resume to reserve the edge and enroll again.".into();
            }
            if w != SIZE_MINIMIZED as usize {
                if app.resizing_sidebar {
                    let mut r = RECT::default();
                    GetWindowRect(h, &mut r);
                    let width = ((r.right - r.left) as f64 / app.scale).round() as i32;
                    let mode = crate::sidebar_layout::resized_mode(app.sidebar_mode, width);
                    app.apply_sidebar_mode(mode);
                }
                app.layout();
            }
            0
        }
        WM_DPICHANGED => {
            app.cancel_peek();
            let r = *(l as *const RECT);
            app.update_font();
            app.publish_panel_options();
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            if app.auto_hide.enabled {
                app.apply_panel_visibility();
            } else {
                app.layout();
            }
            0
        }
        crate::dock::MESSAGE => {
            if w == windows_sys::Win32::UI::Shell::ABN_POSCHANGED as usize {
                if let Err(e) = app.place_dock() {
                    app.show_error(e);
                }
            }
            if w == windows_sys::Win32::UI::Shell::ABN_FULLSCREENAPP as usize {
                app.fullscreen_app = l != 0;
                SetWindowPos(
                    h,
                    if l != 0 { HWND_NOTOPMOST } else { HWND_TOPMOST },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            0
        }
        crate::spatial::PREFS_CHANGED => {
            app.save_preferences();
            0
        }
        crate::spatial::ACTION => {
            let requests = app
                .overview
                .as_ref()
                .map(|w| w.take_actions())
                .unwrap_or_default();
            for request in requests {
                let overview_key = request.context.clone();
                if let Some(id) = crate::custom_groups::id(&overview_key) {
                    if request.action == crate::spatial::REMOVE_FROM_GROUP {
                        if let Some(key) = &request.app_rule {
                            app.custom_groups.remove_app(id, key);
                        } else {
                            app.custom_groups.remove(id, request.handle);
                        }
                        app.save_preferences();
                        continue;
                    }
                    if request.action == crate::spatial::OPEN_APP {
                        app.notice = match app.open_custom(id, Some(request.handle)) {
                            Ok(()) => "Group layout restored.".into(),
                            Err(e) => e,
                        };
                        continue;
                    }
                }
                if let Some(index) = app
                    .previews
                    .iter()
                    .position(|p| request.matches(p.source.handle, p.chrome.token))
                {
                    let handle = request.handle;
                    app.selected = index;
                    let key = app.previews[index].chrome.app_key.clone();
                    let result = match request.action {
                        crate::spatial::OPEN_APP => app.activate_app(&key, Some(handle)),
                        crate::spatial::OPEN_ONLY => {
                            if let Some(id) = crate::custom_groups::id(&overview_key) {
                                app.open_custom_only(id, handle)
                            } else {
                                app.open_only(handle)
                            }
                        }
                        crate::spatial::PARK_ONE => app.park_member(handle),
                        crate::spatial::REMOVE_ONE => app.remove_card(index),
                        crate::spatial::CLOSE_ONE => app.session.managed(handle).and_then(|_| {
                            if PostMessageW(platform::hwnd(handle), WM_CLOSE, 0, 0) != 0 {
                                Ok(())
                            } else {
                                Err(platform::err("Close window"))
                            }
                        }),
                        _ => continue,
                    };
                    app.notice = match result {
                        Ok(()) => match request.action {
                            crate::spatial::OPEN_APP => "App windows restored.",
                            crate::spatial::OPEN_ONLY => "Opened one window; others unchanged.",
                            crate::spatial::PARK_ONE => "Window parked.",
                            crate::spatial::CLOSE_ONE => "Window close requested.",
                            _ => "Window restored and removed from sidebar.",
                        }
                        .into(),
                        Err(e) => e,
                    };
                }
            }
            app.layout();
            0
        }
        crate::window_events::MESSAGE | crate::window_events::FOREGROUND_MESSAGE => {
            if let Some(event) = crate::window_events::decode(msg, w, l) {
                app.handle_window_event(event);
            }
            0
        }
        WM_ENTERSIZEMOVE => {
            app.cancel_peek();
            app.resizing_sidebar = true;
            0
        }
        WM_EXITSIZEMOVE => {
            app.resizing_sidebar = false;
            let mut resized = RECT::default();
            GetWindowRect(h, &mut resized);
            let width = ((resized.right - resized.left) as f64 / app.scale).round() as i32;
            if app.sidebar_mode == crate::sidebar_layout::Mode::Icons {
                let mut r = RECT::default();
                GetWindowRect(h, &mut r);
                SetWindowPos(
                    h,
                    null_mut(),
                    0,
                    0,
                    app.px(crate::sidebar_layout::RAIL_WIDTH),
                    r.bottom - r.top,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            if app.auto_hide.enabled {
                app.expanded_width = if app.sidebar_mode == crate::sidebar_layout::Mode::Icons {
                    crate::sidebar_layout::RAIL_WIDTH
                } else {
                    width.max(108)
                };
            }
            app.remember_preview_width();
            app.save_preferences();
            if let Err(e) = app.place_dock() {
                app.show_error(e);
            }
            app.layout();
            0
        }
        WM_MOUSEWHEEL => {
            let mut cursor = POINT {
                x: (l as u16) as i16 as i32,
                y: ((l >> 16) as u16) as i16 as i32,
            };
            ScreenToClient(h, &mut cursor);
            if cursor.y >= app.viewport()[1] {
                app.wheel_remainder += ((w >> 16) as u16) as i16 as i32;
                let steps = app.wheel_remainder / 120;
                app.wheel_remainder %= 120;
                app.scroll_to(app.scroll - steps * app.px(66));
            }
            0
        }
        WM_VSCROLL => {
            let mut info = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_ALL,
                ..Default::default()
            };
            GetScrollInfo(h, SB_VERT, &mut info);
            let v = app.viewport();
            let next = match (w & 0xffff) as i32 {
                SB_LINEUP => app.scroll - app.px(40),
                SB_LINEDOWN => app.scroll + app.px(40),
                SB_PAGEUP => app.scroll - (v[3] - v[1]),
                SB_PAGEDOWN => app.scroll + (v[3] - v[1]),
                SB_THUMBTRACK | SB_THUMBPOSITION => info.nTrackPos,
                SB_TOP => 0,
                SB_BOTTOM => i32::MAX,
                _ => app.scroll,
            };
            app.scroll_to(next);
            0
        }
        WM_COMMAND => {
            let id = w & 0xffff;
            let source = l as HWND;
            if matches!(id, GROUP_TOGGLE | GROUP_ACTIVATE | GROUP_PARK) {
                let group = app
                    .group_controls
                    .iter()
                    .find(|(_, c)| {
                        c.toggle.handle == source
                            || c.activate.handle == source
                            || c.park.handle == source
                    })
                    .map(|(id, _)| *id);
                if let Some(group) = group {
                    let result = match id {
                        GROUP_TOGGLE => app
                            .groups
                            .group_mut(group)
                            .map(|g| g.collapsed = !g.collapsed),
                        GROUP_ACTIVATE => app.activate_group(group, None),
                        _ => app.park_group(group),
                    };
                    app.notice = match result {
                        Ok(()) => "Group updated.".into(),
                        Err(e) => e,
                    };
                    app.layout();
                }
                return 0;
            }
            if id == APP_TOGGLE {
                if let Some(key) = app
                    .app_controls
                    .iter()
                    .find(|(_, b)| b.handle == source)
                    .map(|(key, _)| key.clone())
                {
                    if app.app_mode {
                        let result = app.activate_app(&key, None);
                        app.notice = match result {
                            Ok(()) => "App windows restored.".into(),
                            Err(e) => e,
                        };
                        app.layout();
                    } else {
                        app.toggle_app_section(key);
                    }
                }
                return 0;
            }
            if w & 0xffff == CARD_REMOVE {
                if let Some(index) = app
                    .previews
                    .iter()
                    .position(|p| p.chrome.button == l as HWND)
                {
                    let result = app.remove_card(index);
                    app.notice = match result {
                        Ok(()) => "Window restored and removed from sidebar.".into(),
                        Err(e) => e,
                    };
                    app.layout();
                }
                return 0;
            }
            app.command(w & 0xffff, ((w >> 16) & 0xffff) as u32);
            0
        }
        WM_TIMER => {
            if w == activation_ui::TIMER {
                app.check_activation_bounds();
            } else if w == 5 {
                app.tick_peek();
            } else if w == 4 {
                app.auto_hide_tick();
            } else if w == 3 {
                app.process_minimize();
            } else if w == 2 {
                app.capture_tick();
            } else {
                app.tick();
            }
            0
        }
        WM_HOTKEY => {
            if w == SHOW_PANEL_HOTKEY as usize {
                app.reveal_panel();
                // Restore only this panel; keep source-window experiments intact.
                ShowWindow(
                    h,
                    if IsIconic(h) != 0 {
                        SW_RESTORE
                    } else {
                        SW_SHOW
                    },
                );
                SetForegroundWindow(h);
                app.layout();
            } else if w == HOTKEY as usize {
                app.command(RESTORE_ALL, 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            if app.auto_hide.hidden {
                app.reveal_panel();
                return 0;
            }
            if app.app_mode {
                let x = (l as u16) as i16 as i32;
                let y = ((l >> 16) as u16) as i16 as i32;
                let target = app.sidebar_preview_at(x, y);
                app.set_sidebar_hover(target);
                if !app.sidebar_mouse_tracking {
                    let mut event = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        dwHoverTime: 0,
                    };
                    app.sidebar_mouse_tracking = TrackMouseEvent(&mut event) != 0;
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            app.sidebar_mouse_tracking = false;
            app.set_sidebar_hover(None);
            0
        }
        WM_LBUTTONDOWN => {
            let x = (l as u16) as i16 as i32;
            let y = ((l >> 16) as u16) as i16 as i32;
            if app.app_mode {
                if app.sidebar_unavailable_at(x, y) {
                    return 0;
                }
                if let Some((handle, _)) = app.sidebar_preview_at(x, y) {
                    let result = if let Some(id) = app
                        .tile_at(x, y)
                        .as_deref()
                        .and_then(crate::custom_groups::id)
                    {
                        app.open_custom_only(id, handle)
                    } else {
                        app.open_only(handle)
                    };
                    app.notice = match result {
                        Ok(()) => "Opened one window; others unchanged.".into(),
                        Err(e) => e,
                    };
                    app.layout();
                } else if let Some(key) = app.tile_at(x, y) {
                    let result = app.activate_app(&key, None);
                    app.notice = match result {
                        Ok(()) => "App windows restored.".into(),
                        Err(e) => e,
                    };
                    app.layout();
                }
                return 0;
            }
            if y < app.viewport()[1] {
                return 0;
            }
            let application = app.rows.iter().find_map(|row| {
                if let crate::groups::Kind::Application(key) = &row.kind {
                    let a = app.row_area(row);
                    if x >= a[0] && x < a[2] && y >= a[1] && y < a[3] {
                        return Some(key.clone());
                    }
                }
                None
            });
            if let Some(key) = application {
                app.toggle_app_section(key);
                return 0;
            }
            for i in 0..app.previews.len() {
                let a = app.card_area(i);
                if x >= a[0] && x < a[2] && y >= a[1] && y < a[3] {
                    app.selected = i;
                    let result = app.activate_selected();
                    app.notice = match result {
                        Ok(()) => "Managed window activated.".into(),
                        Err(e) => e,
                    };
                    app.layout();
                    break;
                }
            }
            0
        }
        WM_LBUTTONDBLCLK => 0,
        WM_PAINT => {
            app.paint();
            0
        }
        WM_CLOSE => {
            app.cancel_peek();
            app.pause_enrollment();
            match app.finish_all() {
                Ok(()) => {
                    app.dock.take();
                    app.tracking.pause();
                    app.diagnostics.take();
                    app.overview.take();
                    app.peek.take();
                    DestroyWindow(h);
                }
                Err(error) => {
                    app.show_error(format!("Close postponed: {error}. Retry Restore all."))
                }
            }
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}

pub fn run(path: PathBuf, benchmark: bool, demo_pid: Option<u32>) -> Result<(), String> {
    run_configured(path, benchmark, demo_pid, None)
}
pub fn run_performance(
    path: PathBuf,
    demo_pid: Option<u32>,
    config: crate::performance::Config,
) -> Result<(), String> {
    run_configured(path, true, demo_pid, Some(config))
}
fn run_configured(
    path: PathBuf,
    benchmark: bool,
    demo_pid: Option<u32>,
    performance: Option<crate::performance::Config>,
) -> Result<(), String> {
    let (preference_store, prefs, preferences_notice) = if benchmark {
        (None, crate::preferences::Preferences::default(), None)
    } else {
        let (store, prefs, notice) =
            crate::preferences::Store::open(path.with_file_name("preferences.json"));
        (Some(store), prefs, notice)
    };
    let mut prefs = prefs;
    if let Some(config) = &performance {
        prefs = config.preferences();
    }
    let startup_auto_hide = prefs.auto_hide;
    let session = Session::new(path)?;
    let guard_handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ,
            0,
            session.guard.id(),
        )
    };
    let app = Box::new(RefCell::new(App {
        window: null_mut(),
        visuals: crate::appearance::Style::new(true),
        app_mode: true,
        sidebar_mode: prefs.layout,
        panel: prefs.docking,
        preference_store,
        preferred_monitor: prefs.monitor.clone(),
        overview_list_visible: prefs.list_visible,
        hover_peek: prefs.hover_peek,
        add_all_on_startup: prefs.add_all_on_startup,
        automatic_updates: prefs.automatic_updates,
        updates: Default::default(),
        update_window: None,
        startup_flow: Default::default(),
        startup_targets: Vec::new(),
        preview_sizes: prefs.preview_sizes,
        background: prefs.background,
        background_swatches: prefs.background_swatches,
        peek: None,
        peek_policy: crate::peek_model::Policy::default(),
        preview_width: prefs.preview_width,
        resizing_sidebar: false,
        auto_hide: crate::auto_hide::State::default(),
        expanded_width: if prefs.layout == crate::sidebar_layout::Mode::Icons {
            crate::sidebar_layout::RAIL_WIDTH
        } else {
            prefs.preview_width
        },
        auto_hide_button: None,
        menu_button: None,
        desktop_button: None,
        new_group_button: None,
        view_desktop_button: None,
        desktop_return: None,
        tiles: Vec::new(),
        group_drag: None,
        drag_preview: None,
        drag_preview_attempted: false,
        app_focus: std::collections::HashMap::new(),
        mini_order: std::collections::HashMap::new(),
        sidebar_hover: None,
        sidebar_mouse_tracking: false,
        active_app: None,
        overview: None,
        overview_context: Default::default(),
        dock: None,
        dock_check: Instant::now(),
        fullscreen_app: false,
        tracking: Default::default(),
        wake_refresh: Default::default(),
        focus_readiness: None,
        foreground_history: Default::default(),
        minimize_handoff: Default::default(),
        tracking_displays: vec![],
        desktop_gate: crate::desktop::Gate::default(),
        pending_minimize: Vec::new(),
        parking_checks: std::collections::HashMap::new(),
        minimize_groups: Default::default(),
        ignore_minimize: std::collections::HashMap::new(),
        scroll: 0,
        wheel_remainder: 0,
        controls: Vec::new(),
        diagnostics: None,
        settings_window: None,
        settings_save_error: None,
        font: null_mut(),
        bold_font: null_mut(),
        candidates: Vec::new(),
        monitors: Vec::new(),
        previews: Vec::new(),
        backend: prefs.backend,
        selected: 0,
        active: None,
        active_group: None,
        groups: crate::groups::Book::default(),
        custom_groups: prefs.custom_groups,
        excluded_apps: prefs.excluded_apps,
        active_custom: None,
        custom_buttons: Default::default(),
        custom_renderers: Default::default(),
        view: crate::groups::View::Applications,
        density: crate::groups::Density::Preview,
        rows: Vec::new(),
        group_controls: std::collections::HashMap::new(),
        app_controls: std::collections::HashMap::new(),
        session,
        activation_timer: false,
        guard_handle: if guard_handle.is_null() {
            None
        } else {
            Some(Handle(guard_handle))
        },
        last_cpu: 0,
        last_sample: Instant::now(),
        benchmark: benchmark.then(Instant::now),
        performance: performance.clone(),
        performance_sources: demo_pid,
        benchmark_seconds: performance
            .as_ref()
            .map(|p| p.seconds)
            .unwrap_or(if demo_pid.is_some() { 20 } else { 65 }),
        benchmark_sample: None,
        peak_memory: 0,
        metrics: "Measuring app + guard...".into(),
        notice: preferences_notice.unwrap_or_else(|| "Minimize a window to add it here.".into()),
        hotkey: false,
        scale: 1.,
    }));
    unsafe {
        let class = wide("StageManagerPrototype.Panel");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(platform::err("Register panel"));
        }
        let h = CreateWindowExW(
            crate::dock::window_styles().0,
            class.as_ptr(),
            wide("SideStage").as_ptr(),
            crate::dock::window_styles().1,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            380,
            850,
            null_mut(),
            null_mut(),
            instance,
            &*app as *const RefCell<App> as _,
        );
        if h.is_null() {
            return Err(platform::err("Create panel"));
        }
        app.borrow_mut().visuals.attach(h);
        app.borrow_mut().move_to_monitor();
        app.borrow_mut().update_font();
        if !benchmark {
            let mut state = app.borrow_mut();
            if let Err(e) = state.start_enrollment() {
                state.show_error(e);
            } else if startup_auto_hide {
                state.set_auto_hide(true);
            }
        }
        if let Some(pid) = demo_pid {
            let mut state = app.borrow_mut();
            let expected = performance.as_ref().map(|p| p.count).unwrap_or(4);
            for c in platform::windows()
                .into_iter()
                .filter(|c| platform::pid(platform::hwnd(c.handle)) == pid)
                .take(expected)
            {
                let thumbnail = Renderer::create(state.backend, h, platform::hwnd(c.handle))?;
                let chrome = crate::cards::Chrome::new(h, platform::hwnd(c.handle), state.font)?;
                state.previews.push(Preview {
                    custom_scope: None,
                    source: c,
                    chrome,
                    parking: None,
                    presented: false,
                    identity: None,
                    latest_placement: None,
                    thumbnail,
                    state: "Preview only".into(),
                });
            }
            if state.previews.len() != expected {
                return Err(format!(
                    "Live benchmark found {} of {expected} fixture sources",
                    state.previews.len()
                ));
            }
        }
        app.borrow_mut().layout();
        ShowWindow(h, SW_SHOW);
        if let Some(config) = &performance {
            if IsWindowVisible(h) == 0 {
                ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            let mut state = app.borrow_mut();
            state.benchmark = Some(Instant::now());
            if state.backend == Backend::Wgc {
                SetTimer(h, 2, 100, None);
            }
            config.snapshot(
                "ready.json",
                Some(state.session.guard.id()),
                demo_pid,
                state
                    .previews
                    .iter()
                    .map(|p| p.thumbnail.status())
                    .collect(),
                Some(IsWindowVisible(h) != 0),
            )?;
        }
        if !benchmark {
            if let Err(error) = crate::start_with_windows::ensure_registered() {
                app.borrow_mut().notice = format!("Windows startup registration: {error}");
            }
            PostMessageW(h, startup_ui::MESSAGE, 0, 0);
        }
        let mut msg = std::mem::zeroed();
        loop {
            app.borrow_mut().sync_activation_timer();
            let result = GetMessageW(&mut msg, null_mut(), 0, 0);
            if result <= 0 {
                break;
            }
            let diagnostics = app
                .borrow()
                .diagnostics
                .as_ref()
                .map(|d| d.handle)
                .unwrap_or(null_mut());
            let settings = app
                .borrow()
                .settings_window
                .as_ref()
                .map(|w| w.handle)
                .unwrap_or(null_mut());
            let overview = app
                .borrow()
                .overview
                .as_ref()
                .map(|w| w.handle)
                .unwrap_or(null_mut());
            let update = app
                .borrow()
                .update_window
                .as_ref()
                .map(|w| w.handle)
                .unwrap_or(null_mut());
            if msg.message == WM_RBUTTONDOWN {
                let mut state = app.borrow_mut();
                let sidebar = msg.hwnd == h || IsChild(h, msg.hwnd) != 0;
                let visible = state
                    .overview
                    .as_ref()
                    .filter(|window| sidebar && window.visible())
                    .map(|window| window.key());
                if !sidebar {
                    state.overview_context.clear();
                } else {
                    state.overview_context.capture(visible);
                }
            } else if matches!(
                msg.message,
                WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_KEYDOWN | WM_CANCELMODE
            ) {
                app.borrow_mut().overview_context.clear();
            }
            crate::spatial::dismiss_outside(overview, &msg);
            if (update.is_null()
                || IsWindowVisible(update) == 0
                || IsDialogMessageW(update, &msg) == 0)
                && (settings.is_null()
                    || IsWindowVisible(settings) == 0
                    || IsDialogMessageW(settings, &msg) == 0)
                && (overview.is_null()
                    || IsWindowVisible(overview) == 0
                    || IsDialogMessageW(overview, &msg) == 0)
                && (diagnostics.is_null()
                    || IsWindowVisible(diagnostics) == 0
                    || IsDialogMessageW(diagnostics, &msg) == 0)
                && IsDialogMessageW(h, &msg) == 0
            {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if msg.message == WM_RBUTTONUP {
                app.borrow_mut().overview_context.clear();
            }
        }
        app.borrow_mut().previews.clear();
        app.borrow_mut().settings_window.take();
        app.borrow_mut().update_window.take();
        app.borrow_mut().diagnostics.take();
        app.borrow_mut().overview.take();
        if !app.borrow().font.is_null() {
            DeleteObject(app.borrow().font);
        }
        if !app.borrow().bold_font.is_null() {
            DeleteObject(app.borrow().bold_font);
        }
    }
    Ok(())
}

unsafe fn request_show_desktop(ptr: *const RefCell<App>, h: HWND) -> bool {
    let selective;
    {
        let Ok(mut app) = (*ptr).try_borrow_mut() else {
            return false;
        };
        let managed = app.previews.len();
        let queued = app.pending_minimize.len();
        let enabled = app.tracking.enabled() && app.hotkey && app.session.healthy();
        if !app.desktop_gate.eligible(managed, queued, enabled) {
            return false;
        }
        selective = if app.excluded_apps.0.is_empty() {
            None
        } else {
            Some(
                platform::windows()
                    .into_iter()
                    .filter(|c| {
                        !app.user_excluded(c.handle) && IsIconic(platform::hwnd(c.handle)) == 0
                    })
                    .filter_map(|c| {
                        custom_ui::SelectionTicket::new(c.handle).map(|ticket| (c.handle, ticket))
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let open = selective
            .as_ref()
            .map(|targets| !targets.is_empty())
            .unwrap_or_else(crate::desktop::has_open_windows);
        if !app.desktop_gate.begin(managed, queued, enabled, open) {
            app.update_desktop_button();
            return false;
        }
        EnableWindow(app.control(SHOW_DESKTOP), 0);
        if let Some(b) = &app.desktop_button {
            b.hint("Adding open windows. Please wait.");
        }
    }
    // COM can pump messages. Keep App unborrowed so minimize events are not discarded.
    let result = if let Some(targets) = selective {
        let mut requested = 0;
        for (handle, ticket) in targets {
            if ticket.valid() && ShowWindowAsync(platform::hwnd(handle), SW_MINIMIZE) != 0 {
                requested += 1;
            }
        }
        if requested == 0 {
            Err("No eligible windows could be minimized; excluded apps were left alone.".into())
        } else {
            Ok(())
        }
    } else {
        crate::desktop::invoke()
    };
    let succeeded = result.is_ok();
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        app.desktop_gate.complete(result.is_ok());
        app.notice = match result {
            Ok(()) => "Add all windows requested.".into(),
            Err(e) => e,
        };
        app.layout();
    }
    PostMessageW(h, WM_NULL, 0, 0);
    succeeded
}

unsafe fn panel_hidden(h: HWND) -> bool {
    !GetPropW(h, windows_sys::core::w!("StageManager.AutoHidden")).is_null()
}
