//! One application action path for Settings, menus, toolbar controls and future flows.
use super::*;
use crate::settings_model::{Change, Values};
impl App {
    pub(super) unsafe fn settings_values(&self) -> Values {
        let index = SendMessageW(self.control(MONITOR), CB_GETCURSEL, 0, 0) as usize;
        Values {
            layout: self.sidebar_mode,
            panel: self.panel,
            auto_hide: self.auto_hide.enabled,
            startup: self.add_all_on_startup,
            start_with_windows: crate::start_with_windows::enabled().unwrap_or(false),
            updates: self.automatic_updates,
            peek: self.hover_peek,
            sizes: self.preview_sizes,
            background: self.background,
            order: self.custom_groups.order,
            backend: self.backend,
            monitor: self
                .monitors
                .get(index)
                .map(|m| m.label.clone())
                .or_else(|| self.preferred_monitor.clone())
                .unwrap_or_default(),
        }
    }
    pub(super) unsafe fn sync_settings(&self) {
        if let Some(window) = &self.settings_window {
            window.update(
                self.settings_values(),
                self.monitors.iter().map(|m| m.label.clone()).collect(),
                self.settings_save_error.clone(),
            );
        }
    }
    pub(super) unsafe fn show_settings(&mut self) -> Result<(), String> {
        if self.settings_window.is_none() {
            self.settings_window = Some(crate::settings_window::Window::new(self.window)?);
        }
        self.sync_settings();
        self.settings_window.as_ref().unwrap().show();
        Ok(())
    }
    pub(super) unsafe fn run_setting(&mut self, change: Change) {
        let result = self.apply_setting(change.clone());
        if let Err(error) = &result {
            self.notice = error.message.clone();
        }
        self.sync_settings();
        if let Some(window) = &self.settings_window {
            window.finish(change, result);
        }
        self.sync_diagnostics();
    }
    unsafe fn apply_setting(
        &mut self,
        change: Change,
    ) -> Result<(), crate::settings_model::Failure> {
        self.apply_setting_native(change)
            .map_err(crate::settings_model::Failure::apply)?;
        self.save_preferences_result()
            .map_err(crate::settings_model::Failure::save)
    }
    unsafe fn apply_setting_native(&mut self, change: Change) -> Result<(), String> {
        let mut projected = self.settings_values();
        change.project(&mut projected)?;
        match change {
            Change::Layout(mode) => {
                self.set_sidebar_mode(mode);
                self.place_dock()?;
            }
            Change::Side(side) => {
                let mut options = self.panel;
                options.side = side;
                self.set_panel_options(options);
                self.place_dock()?;
            }
            Change::Target(target) => {
                let mut options = self.panel;
                options.target = target;
                self.set_panel_options(options);
                self.place_dock()?;
            }
            Change::AutoHide(enabled) => {
                if enabled && self.dock.is_none() {
                    return Err("Resume enrollment before enabling auto-hide.".into());
                }
                self.set_auto_hide(enabled);
                self.place_dock()?;
            }
            Change::Startup(enabled) => self.add_all_on_startup = enabled,
            Change::Updates(enabled) => self.automatic_updates = enabled,
            Change::StartWithWindows(enabled) => crate::start_with_windows::set(enabled)?,
            Change::Peek(enabled) => {
                self.hover_peek = enabled;
                self.cancel_peek();
            }
            Change::HoverSize(percent) => {
                self.preview_sizes
                    .set(crate::preview_size::Kind::Hover, percent)?;
                self.cancel_peek();
            }
            Change::FlyoutSize(percent) => {
                self.preview_sizes
                    .set(crate::preview_size::Kind::Flyout, percent)?;
                self.sync_overview();
            }
            Change::Background(background) => {
                self.background = background;
                self.visuals.set_sidebar_background(background);
            }
            Change::Order(order) => {
                self.cancel_group_drag();
                self.custom_groups.order = order;
            }
            Change::Backend(backend) => {
                SendMessageW(
                    self.control(BACKEND),
                    CB_SETCURSEL,
                    usize::from(backend == Backend::Wgc),
                    0,
                );
                self.switch_backend()?;
            }
            Change::Monitor(name) => {
                let index = self
                    .monitors
                    .iter()
                    .position(|m| m.label == name)
                    .ok_or("That monitor is no longer available")?;
                SendMessageW(self.control(MONITOR), CB_SETCURSEL, index, 0);
                self.move_to_monitor();
                self.place_dock()?;
            }
        }
        self.update_font();
        self.layout();
        Ok(())
    }
    pub(super) unsafe fn setting_command(&self, id: usize, n: u32) -> Option<Change> {
        use crate::panel_geometry::{Side, Target};
        use crate::sidebar_layout::Mode;
        Some(match id {
            DOCK_LEFT => Change::Side(Side::Left),
            DOCK_RIGHT => Change::Side(Side::Right),
            TARGET_PIXEL => Change::Target(Target::VisiblePixel),
            TARGET_NARROW => Change::Target(Target::Narrow),
            TARGET_STANDARD => Change::Target(Target::Standard),
            TARGET_WIDE => Change::Target(Target::Wide),
            BACKGROUND_DEFAULT => Change::Background(None),
            HOVER_PEEK => Change::Peek(!self.hover_peek),
            SIDEBAR_AUTO_HIDE => Change::AutoHide(!self.auto_hide.enabled),
            SIDEBAR_PREVIEWS => Change::Layout(Mode::Previews),
            SIDEBAR_ICONS => Change::Layout(Mode::Icons),
            BACKEND if n == CBN_SELCHANGE => Change::Backend(
                if SendMessageW(self.control(BACKEND), CB_GETCURSEL, 0, 0) == 1 {
                    Backend::Wgc
                } else {
                    Backend::Dwm
                },
            ),
            MONITOR if n == CBN_SELCHANGE => Change::Monitor(self.settings_values().monitor),
            _ => return None,
        })
    }
}
pub(super) unsafe fn handle(ptr: *const RefCell<App>, h: HWND, msg: u32, w: WPARAM) -> bool {
    if msg == WM_COMMAND && w & 0xffff == crate::controls::SETTINGS {
        if let Ok(mut app) = (*ptr).try_borrow_mut() {
            if let Err(error) = app.show_settings() {
                app.show_error(error);
            }
        }
        return true;
    }
    if msg != crate::settings_window::MESSAGE {
        return false;
    }
    let requests = {
        let Ok(app) = (*ptr).try_borrow() else {
            PostMessageW(h, msg, w, 0);
            return true;
        };
        app.settings_window
            .as_ref()
            .map(|window| window.take())
            .unwrap_or_default()
    };
    for request in requests {
        match request {
            crate::settings_window::Request::Change(change) => {
                if let Ok(mut app) = (*ptr).try_borrow_mut() {
                    app.run_setting(change);
                }
            }
            crate::settings_window::Request::Command(command) => {
                if command == REPAIR_DOCK {
                    if let Ok(mut app) = (*ptr).try_borrow_mut() {
                        let text = match app.repair_dock() {
                            Ok(()) => "Sidebar desktop reservation restored.".to_string(),
                            Err(e) => e,
                        };
                        app.notice = text.clone();
                        if let Some(window) = &app.settings_window {
                            window.action_feedback(&text);
                        }
                    }
                } else {
                    PostMessageW(h, WM_COMMAND, command, 0);
                }
            }
            crate::settings_window::Request::SaveAgain => {
                if let Ok(mut app) = (*ptr).try_borrow_mut() {
                    let result = app.save_preferences_result();
                    app.sync_settings();
                    if let Some(window) = &app.settings_window {
                        window.saved_again(result);
                    }
                }
            }
        }
    }
    true
}
