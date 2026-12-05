//! Workspace menus run outside App borrows; actions reuse managed-window recovery.
use super::*;
use crate::{
    custom_groups::{self, Entry},
    dialogs::Item,
    spatial_model::Member,
};
pub const MANAGE: u32 = crate::spatial::MANAGE_GROUP;
pub const ADD: u32 = crate::spatial::ADD_GROUP_WINDOW;
pub const REPLACE: u32 = crate::spatial::REPLACE_GROUP_WINDOW;
pub(super) struct SelectionTicket {
    window: HWND,
    marker: String,
}
impl SelectionTicket {
    pub(super) unsafe fn new(handle: u64) -> Option<Self> {
        let marker = format!(
            "StageManagerPrototype.Selection.{}.{}",
            handle,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let window = platform::hwnd(handle);
        (SetPropW(window, wide(&marker).as_ptr(), 1usize as HANDLE) != 0)
            .then_some(Self { window, marker })
    }
    pub(super) unsafe fn valid(&self) -> bool {
        GetPropW(self.window, wide(&self.marker).as_ptr()) as usize == 1
    }
}
impl Drop for SelectionTicket {
    fn drop(&mut self) {
        unsafe {
            RemovePropW(self.window, wide(&self.marker).as_ptr());
        }
    }
}
pub(super) unsafe fn marker_matches(e: &Entry) -> bool {
    GetPropW(platform::hwnd(e.layout.hwnd), wide(&e.marker).as_ptr()) as usize == 1
        && platform::pid(platform::hwnd(e.layout.hwnd)) == e.layout.pid
        && platform::process(e.layout.pid)
            .ok()
            .and_then(|p| platform::times(p.0))
            .is_some_and(|t| t.0 == e.layout.process_created)
}
impl App {
    pub(super) unsafe fn leave_custom(&mut self, next: Option<u64>) -> Result<(), String> {
        if self.active_custom == next {
            return Ok(());
        }
        if let Some(id) = self.active_custom {
            if let Ok(group) = self.custom_groups.group(id) {
                let handles = group
                    .entries
                    .iter()
                    .filter(|e| {
                        marker_matches(e)
                            && self.previews.iter().any(|p| {
                                p.source.handle == e.layout.hwnd
                                    && p.parking.is_none()
                                    && p.identity.as_ref().is_some_and(|w| e.matches(w))
                            })
                    })
                    .map(|e| e.layout.hwnd)
                    .collect::<Vec<_>>();
                let updates = handles
                    .into_iter()
                    .map(|h| self.custom_entry(h))
                    .collect::<Result<Vec<_>, _>>()?;
                self.custom_groups.autosave(id, updates)?;
                self.save_preferences();
            }
        }
        self.active_custom = next;
        Ok(())
    }
    pub(super) unsafe fn custom_entry(&self, handle: u64) -> Result<Entry, String> {
        let current = self.session.managed(handle)?;
        let p = self
            .previews
            .iter()
            .find(|p| p.source.handle == handle)
            .ok_or("Window no longer managed")?;
        if p.parking.is_some() {
            return Err("Window is still preparing; try again shortly".into());
        }
        let mut layout = if p.presented && IsIconic(platform::hwnd(handle)) == 0 {
            platform::working_snapshot(
                platform::hwnd(handle),
                &current.property,
                p.latest_placement.as_ref(),
            )?
        } else {
            p.latest_placement.clone().unwrap_or(current)
        };
        crate::model::before_minimize(&mut layout);
        let marker = self
            .custom_groups
            .groups
            .iter()
            .flat_map(|g| &g.entries)
            .chain(self.custom_groups.app_layouts.iter())
            .find(|e| e.matches(&layout) && marker_matches(e))
            .map(|e| e.marker.clone())
            .unwrap_or_else(|| {
                format!(
                    "StageManagerPrototype.Workspace.{}.{}.{}",
                    layout.pid,
                    layout.hwnd,
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                )
            });
        if SetPropW(
            platform::hwnd(handle),
            wide(&marker).as_ptr(),
            1usize as HANDLE,
        ) == 0
        {
            return Err(platform::err("Mark workspace window"));
        }
        Ok(Entry {
            marker,
            title: p.source.title.clone(),
            app_key: p.chrome.app_key.clone(),
            layout,
        })
    }
    pub(super) unsafe fn custom_members(&self, id: u64) -> Vec<Member> {
        let mut members: Vec<Member> = self
            .custom_groups
            .group(id)
            .map(|g| {
                g.entries
                    .iter()
                    .map(|e| {
                        let p = self.previews.iter().find(|p| {
                            p.source.handle == e.layout.hwnd
                                && p.identity.as_ref().is_some_and(|w| {
                                    e.matches(w) && marker_matches(e) && platform::same_window(w)
                                })
                        });
                        Member {
                            closed: !self.excluded_apps.contains(&e.app_key)
                                && p.is_none()
                                && !marker_matches(e),
                            handle: e.layout.hwnd,
                            token: if self.excluded_apps.contains(&e.app_key) {
                                0
                            } else {
                                p.map(|p| p.chrome.token).unwrap_or(0)
                            },
                            title: if self.excluded_apps.contains(&e.app_key) {
                                format!("App excluded — {}", e.title)
                            } else if p.is_some() {
                                e.title.clone()
                            } else {
                                format!(
                                    "{} — {}",
                                    if marker_matches(e) {
                                        "Not managed"
                                    } else {
                                        "Application closed"
                                    },
                                    e.title
                                )
                            },
                            frame: {
                                let layout = platform::resolved_layout(&e.layout);
                                layout
                                    .frame
                                    .or(layout.normal_screen)
                                    .unwrap_or(layout.normal)
                            },
                            focused: p.is_some() && self.active == Some(e.layout.hwnd),
                            ready: !self.excluded_apps.contains(&e.app_key)
                                && p.is_some_and(|p| p.parking.is_none()),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        members.sort_by_key(|m: &Member| m.available());
        members
    }
    pub(super) unsafe fn open_custom(
        &mut self,
        id: u64,
        requested: Option<u64>,
    ) -> Result<(), String> {
        self.cancel_peek();
        self.custom_groups.group(id)?;
        self.capture_app_layouts()?;
        self.leave_custom(None)?;
        let entries = self
            .custom_groups
            .group(id)?
            .entries
            .iter()
            .filter(|e| !self.excluded_apps.contains(&e.app_key))
            .cloned()
            .collect::<Vec<_>>();
        for e in &entries {
            if !self
                .previews
                .iter()
                .any(|p| p.source.handle == e.layout.hwnd)
                && marker_matches(e)
            {
                if let Some(candidate) = self.allowed_candidate(platform::hwnd(e.layout.hwnd)) {
                    self.track_visible(candidate)?;
                }
            }
        }
        let targets = entries
            .iter()
            .filter_map(|e| {
                self.previews
                    .iter()
                    .find(|p| {
                        p.source.handle == e.layout.hwnd
                            && p.identity.as_ref().is_some_and(|w| {
                                e.matches(w) && marker_matches(e) && platform::same_window(w)
                            })
                    })
                    .map(|p| p.source.handle)
            })
            .collect::<Vec<_>>();
        if targets.is_empty() {
            self.activate_stage(&[], None, None)?;
            self.active = None;
            self.active_custom = Some(id);
            self.active_app = Some(custom_groups::key(id));
            self.custom_groups.used(id);
            if self.custom_groups.active_first() {
                self.scroll = 0;
            }
            self.save_preferences();
            if let Some(w) = &self.overview {
                w.hide();
            }
            return Ok(());
        }
        self.capture_app_layouts()?;
        self.remember_presented()?;
        // Park other managed windows through the same switching action as app tiles.
        self.activate_stage(&targets, None, None)?;
        for e in entries.iter().filter(|e| targets.contains(&e.layout.hwnd)) {
            let original = self.session.managed(e.layout.hwnd)?;
            let layout = custom_groups::visible_placement(
                e.placement(&original)?,
                &self
                    .monitors
                    .iter()
                    .map(|m| [m.area.left, m.area.top, m.area.right, m.area.bottom])
                    .collect::<Vec<_>>(),
            );
            self.session.show(e.layout.hwnd, Some(&layout))?;
            if let Some(p) = self
                .previews
                .iter_mut()
                .find(|p| p.source.handle == e.layout.hwnd)
            {
                p.latest_placement = Some(layout);
                p.custom_scope = Some(id);
                p.presented = true;
                p.parking = None;
                p.state = "Shown".into();
            }
        }
        let focus = requested
            .filter(|h| targets.contains(h))
            .unwrap_or(targets[0]);
        self.session.focus(focus)?;
        self.active = Some(focus);
        self.active_app = Some(custom_groups::key(id));
        self.active_custom = Some(id);
        self.custom_groups.used(id);
        if self.custom_groups.active_first() {
            self.scroll = 0;
        }
        self.save_preferences();
        if let Some(w) = &self.overview {
            w.hide();
        }
        Ok(())
    }
    pub(super) unsafe fn open_custom_only(&mut self, id: u64, handle: u64) -> Result<(), String> {
        self.open_window_gesture(handle, Some(id))
    }
    pub(super) unsafe fn save_custom_layout(&mut self, id: u64) -> Result<(), String> {
        let handles = self
            .custom_groups
            .group(id)?
            .entries
            .iter()
            .filter(|e| {
                marker_matches(e)
                    && self.previews.iter().any(|p| {
                        p.source.handle == e.layout.hwnd
                            && p.identity.as_ref().is_some_and(|w| e.matches(w))
                    })
            })
            .map(|e| e.layout.hwnd)
            .collect::<Vec<_>>();
        let entries = handles
            .into_iter()
            .filter(|h| {
                self.previews
                    .iter()
                    .any(|p| p.source.handle == *h && p.presented)
            })
            .map(|h| self.custom_entry(h))
            .collect::<Result<Vec<_>, _>>()?;
        if entries.is_empty() {
            return Err("Open group windows and arrange them before saving their layout".into());
        }
        for e in entries {
            self.custom_groups.save_entry(id, e)?;
        }
        self.save_preferences();
        Ok(())
    }
}
unsafe fn point(owner: HWND) -> POINT {
    let mut p = POINT::default();
    if GetCursorPos(&mut p) == 0 {
        let mut r = RECT::default();
        GetWindowRect(owner, &mut r);
        p = POINT {
            x: r.left + 20,
            y: r.top + 40,
        };
    }
    p
}
unsafe fn prompt(
    ptr: *const RefCell<App>,
    owner: HWND,
    existing: Option<u64>,
    visible: bool,
) -> Result<(), String> {
    let (candidates, initial) = {
        let app = (*ptr).borrow();
        let monitor = MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST);
        let candidates = if visible {
            platform::windows()
                .into_iter()
                .filter(|c| {
                    if app.user_excluded(c.handle) {
                        return false;
                    }
                    let h = platform::hwnd(c.handle);
                    if IsIconic(h) != 0 || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) != monitor
                    {
                        return false;
                    }
                    let mut r = RECT::default();
                    GetWindowRect(h, &mut r) != 0
                        && !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null()
                })
                .collect::<Vec<_>>()
        } else {
            app.previews
                .iter()
                .filter(|p| p.parking.is_none() && !app.user_excluded(p.source.handle))
                .map(|p| p.source.clone())
                .collect()
        };
        let initial = (1..10000)
            .map(|i| format!("Workspace {i}"))
            .find(|name| {
                !app.custom_groups
                    .groups
                    .iter()
                    .any(|g| g.name.eq_ignore_ascii_case(name))
            })
            .unwrap_or("Workspace".into());
        let initial = if let Some(id) = existing {
            app.custom_groups.group(id)?.name.clone()
        } else {
            initial
        };
        (candidates, initial)
    };
    if candidates.is_empty() {
        return Err("No eligible windows available for this selection".into());
    }
    // Capture full identities before the native dialog pumps timers and events.
    let tickets = candidates
        .iter()
        .map(|c| SelectionTicket::new(c.handle))
        .collect::<Vec<_>>();
    let identities = candidates
        .iter()
        .map(|c| {
            let h = platform::hwnd(c.handle);
            (
                platform::pid(h),
                platform::process(platform::pid(h))
                    .ok()
                    .and_then(|p| platform::times(p.0))
                    .map(|t| t.0),
            )
        })
        .collect::<Vec<_>>();
    let labels = {
        let app = (*ptr).borrow();
        candidates
            .iter()
            .map(|c| {
                if !visible {
                    app.previews
                        .iter()
                        .find(|p| p.source.handle == c.handle)
                        .map(|p| format!("{} — {}", p.chrome.app_name, c.title))
                        .unwrap_or_else(|| c.title.clone())
                } else {
                    c.title.clone()
                }
            })
            .collect::<Vec<_>>()
    };
    let answer = crate::dialogs::labelled_prompt(
        owner,
        if existing.is_some() {
            "Add windows to custom group"
        } else {
            "Create custom group from windows"
        },
        &initial,
        Some(&labels),
        crate::dialogs::PromptLabels {
            field: if existing.is_some() {
                "Existing group"
            } else {
                "Group name"
            },
            hint: Some(if visible {
                "Review visible windows on this monitor. App grouping and existing layouts are kept."
            } else {
                "All staged windows are listed, including parked windows in other apps and groups. Select the windows to include."
            }),
            confirm: if existing.is_some() {
                "Add selected windows"
            } else {
                "Create group"
            },
            readonly: existing.is_some(),
            selected: None,
            allow_empty: false,
        },
        None,
    )?;
    if let Some(answer) = answer {
        let mut app = (*ptr).borrow_mut();
        if existing.is_none() {
            app.custom_groups.name(&answer.name, None)?;
        }
        if answer.selected.is_empty() {
            return Err("Select at least one window".into());
        }
        let mut entries = Vec::new();
        for index in answer.selected {
            if let Some(c) = candidates.get(index) {
                let h = platform::hwnd(c.handle);
                let now = (
                    platform::pid(h),
                    platform::process(platform::pid(h))
                        .ok()
                        .and_then(|p| platform::times(p.0))
                        .map(|t| t.0),
                );
                if !tickets[index].as_ref().is_some_and(|ticket| ticket.valid())
                    || now != identities[index]
                    || now.1.is_none()
                    || app.allowed_candidate(h).is_none()
                {
                    return Err(
                        "A selected window closed or changed identity; review the selection again"
                            .into(),
                    );
                }
                if visible
                    && (IsIconic(h) != 0
                        || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
                            != MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST))
                {
                    return Err("A selected window is no longer visible on this monitor".into());
                }
                if visible {
                    app.track_visible(c.clone())?;
                }
                entries.push(app.custom_entry(c.handle)?);
            }
        }
        if let Some(id) = existing {
            for e in entries {
                app.custom_groups.add(id, e)?;
            }
        } else {
            app.custom_groups.create(&answer.name, entries)?;
        }
        app.save_preferences();
        app.layout();
    }
    Ok(())
}
unsafe fn manage(ptr: *const RefCell<App>, owner: HWND, id: u64) -> Result<(), String> {
    let (name, mut ordering) = {
        let app = (*ptr).borrow();
        let name = app.custom_groups.group(id)?.name.clone();
        let mut items = super::group_order_ui::move_items(&app.custom_groups, id);
        items.push(super::group_order_ui::menu(app.custom_groups.order));
        (name, items)
    };
    let mut items = vec![
        Item::Action(1, "Open group (saved layout)".into(), false),
        Item::Action(2, "Open spatial overview".into(), false),
        Item::Action(7, "Park group".into(), false),
        Item::Separator,
        Item::Action(3, "Save current layout".into(), false),
        Item::Action(4, "Edit members…".into(), false),
        Item::Action(5, "Rename group…".into(), false),
        Item::Separator,
    ];
    items.append(&mut ordering);
    items.push(Item::Separator);
    items.push(Item::Action(
        6,
        "Delete group (keep windows managed)".into(),
        false,
    ));
    let action = crate::dialogs::popup(owner, &items, point(owner))?;
    if action == 4 {
        return super::membership_ui::edit(ptr, owner, id);
    }
    let renamed = if action == 5 {
        crate::dialogs::text_prompt(
            owner,
            "Rename custom group",
            &name,
            None,
            "Group name",
            None,
            None,
        )?
        .map(|a| a.name)
    } else {
        None
    };
    let mut app = (*ptr).borrow_mut();
    match action {
        1 => app.open_custom(id, None)?,
        2 => app.open_overview(custom_groups::key(id))?,
        3 => app.save_custom_layout(id)?,
        8 | 9 => {
            app.custom_groups.move_group(id, action == 8)?;
            app.save_preferences();
        }
        x if x == GROUP_ORDER_MANUAL as u32 || x == GROUP_ORDER_RECENT as u32 => {
            app.set_group_order(if x == GROUP_ORDER_MANUAL as u32 {
                custom_groups::Order::Manual
            } else {
                custom_groups::Order::RecentlyUsed
            });
        }
        7 => {
            for member in app.custom_members(id).into_iter().filter(|m| m.token != 0) {
                app.park_member(member.handle)?;
            }
        }
        5 => {
            if let Some(name) = renamed {
                app.custom_groups.rename(id, &name)?;
                app.save_preferences();
            }
        }
        6 => {
            if app.active_custom == Some(id) {
                app.active_custom = None;
            }
            app.custom_groups.delete(id);
            app.save_preferences();
            if let Some(w) = &app.overview {
                if w.key() == custom_groups::key(id) {
                    w.hide();
                }
            }
        }
        _ => {}
    }
    app.layout();
    Ok(())
}
unsafe fn global(ptr: *const RefCell<App>, owner: HWND) -> Result<(), String> {
    let mut items = vec![
        Item::Action(1, "Create group from visible windows…".into(), false),
        Item::Action(2, "Create group from all staged windows…".into(), false),
        Item::Separator,
    ];
    let groups = {
        let app = (*ptr).borrow();
        items.push(super::group_order_ui::menu(app.custom_groups.order));
        items.push(Item::Separator);
        app.custom_groups
            .ordered(app.active_custom)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>()
    };
    for (i, g) in groups.iter().enumerate() {
        items.push(Item::Action(
            1000 + i as u32,
            format!("{} · {} windows", g.name, g.entries.len()),
            false,
        ));
    }
    let choice = crate::dialogs::popup(owner, &items, point(owner))?;
    match choice {
        1 => prompt(ptr, owner, None, true),
        2 => prompt(ptr, owner, None, false),
        x if x == GROUP_ORDER_MANUAL as u32 || x == GROUP_ORDER_RECENT as u32 => {
            (*ptr)
                .borrow_mut()
                .set_group_order(if x == GROUP_ORDER_MANUAL as u32 {
                    custom_groups::Order::Manual
                } else {
                    custom_groups::Order::RecentlyUsed
                });
            Ok(())
        }
        c if c >= 1000 => {
            if let Some(g) = groups.get((c - 1000) as usize) {
                manage(ptr, owner, g.id)
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}
unsafe fn add_window(
    ptr: *const RefCell<App>,
    owner: HWND,
    handle: u64,
    token: u64,
) -> Result<(), String> {
    let groups = {
        let app = (*ptr).borrow();
        if !app
            .previews
            .iter()
            .any(|p| p.source.handle == handle && p.chrome.token == token)
        {
            return Err("Window is no longer managed".into());
        }
        app.custom_groups.groups.clone()
    };
    let mut items = vec![Item::Action(
        1,
        "New custom group with this window…".into(),
        false,
    )];
    for (i, g) in groups.iter().enumerate() {
        items.push(Item::Action(
            1000 + i as u32,
            g.name.clone(),
            g.entries.iter().any(|e| e.layout.hwnd == handle),
        ));
    }
    let choice = crate::dialogs::popup(owner, &items, point(owner))?;
    if choice == 0 {
        return Ok(());
    }
    let name = if choice == 1 {
        crate::dialogs::text_prompt(
            owner,
            "Create custom group",
            "Workspace",
            None,
            "Group name",
            None,
            None,
        )?
        .map(|a| a.name)
    } else {
        None
    };
    if choice == 1 && name.is_none() {
        return Ok(());
    }
    let mut app = (*ptr).borrow_mut();
    if !app
        .previews
        .iter()
        .any(|p| p.source.handle == handle && p.chrome.token == token)
    {
        return Err("Window changed while the menu was open".into());
    }
    let e = app.custom_entry(handle)?;
    if choice == 1 {
        if let Some(name) = name {
            app.custom_groups.create(&name, vec![e])?;
        }
    } else if choice >= 1000 {
        if let Some(g) = groups.get((choice - 1000) as usize) {
            app.custom_groups.add(g.id, e)?;
            app.adopt_active_members(g.id)?;
        }
    }
    app.save_preferences();
    app.layout();
    Ok(())
}
pub(super) unsafe fn handle(
    ptr: *const RefCell<App>,
    owner: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> bool {
    if !((msg == WM_COMMAND
        && matches!(
            w & 0xffff,
            CUSTOM_GROUPS | CUSTOM_GROUP_MENU | NEW_GROUP | GROUP_ORDER_MANUAL | GROUP_ORDER_RECENT
        ))
        || msg == MANAGE
        || msg == ADD
        || msg == REPLACE)
    {
        return false;
    }
    if msg == WM_COMMAND && w & 0xffff == CUSTOM_GROUP_MENU && (w >> 16) as u32 != BN_CLICKED {
        return true;
    }
    let property = windows_sys::core::w!("StageManager.CustomMenuOpen");
    if !GetPropW(owner, property).is_null() {
        return true;
    }
    {
        let mut app = (*ptr).borrow_mut();
        app.cancel_peek();
        app.reveal_panel();
    }
    SetPropW(owner, property, 1usize as HANDLE);
    SetPropW(
        owner,
        windows_sys::core::w!("StageManager.MenuOpen"),
        1usize as HANDLE,
    );
    let result =
        if msg == WM_COMMAND && matches!(w & 0xffff, GROUP_ORDER_MANUAL | GROUP_ORDER_RECENT) {
            (*ptr)
                .borrow_mut()
                .set_group_order(if w & 0xffff == GROUP_ORDER_MANUAL {
                    custom_groups::Order::Manual
                } else {
                    custom_groups::Order::RecentlyUsed
                });
            Ok(())
        } else if msg == WM_COMMAND && w & 0xffff == NEW_GROUP {
            let visible = (*ptr).borrow().previews.is_empty();
            prompt(ptr, owner, None, visible)
        } else if msg == WM_COMMAND && w & 0xffff == CUSTOM_GROUP_MENU {
            let id = (*ptr)
                .borrow()
                .custom_buttons
                .iter()
                .find(|(_, button)| button.handle == l as HWND)
                .map(|(id, _)| *id);
            if let Some(id) = id {
                manage(ptr, owner, id)
            } else {
                Ok(())
            }
        } else {
            match msg {
                MANAGE => manage(ptr, owner, w as u64),
                ADD => add_window(ptr, owner, w as u64, l as u64),
                REPLACE => super::replacement_ui::replace(ptr, owner, w as u64, l as u64),
                _ => global(ptr, owner),
            }
        };
    RemovePropW(owner, property);
    RemovePropW(owner, windows_sys::core::w!("StageManager.MenuOpen"));
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        app.auto_hide.hold_open();
        if let Err(e) = result {
            app.notice = e;
            app.sync_diagnostics();
        }
        app.layout();
    }
    true
}
