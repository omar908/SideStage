//! Menus run outside App borrows so native modal loops keep guard timers alive.
use super::*;
use crate::dialogs::Item;
#[derive(Clone, Copy)]
enum Target {
    Global,
    Window(u64),
    Group(crate::groups::Id),
}
struct OpenWindow {
    candidate: Candidate,
    pid: u32,
    created: u64,
}
impl OpenWindow {
    unsafe fn still_open(&self) -> bool {
        let h = platform::hwnd(self.candidate.handle);
        if platform::pid(h) != self.pid || IsIconic(h) != 0 || platform::candidate(h).is_none() {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r) == 0 || MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null() {
            return false;
        }
        platform::process(self.pid)
            .ok()
            .and_then(|p| platform::times(p.0))
            .is_some_and(|t| t.0 == self.created)
    }
}
unsafe fn open_windows() -> Vec<OpenWindow> {
    platform::windows()
        .into_iter()
        .filter_map(|c| {
            let h = platform::hwnd(c.handle);
            if IsIconic(h) != 0 {
                return None;
            }
            let mut r = RECT::default();
            if GetWindowRect(h, &mut r) == 0 || MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null()
            {
                return None;
            }
            let pid = platform::pid(h);
            let created = platform::process(pid)
                .ok()
                .and_then(|p| platform::times(p.0))
                .map(|t| t.0)?;
            Some(OpenWindow {
                candidate: c,
                pid,
                created,
            })
        })
        .collect()
}
impl App {
    fn suggested_group_name(&self, prefix: &str) -> String {
        (1..10000)
            .map(|i| format!("{prefix} {i}"))
            .find(|name| {
                !self
                    .groups
                    .groups
                    .iter()
                    .any(|g| g.name.eq_ignore_ascii_case(name))
            })
            .unwrap_or_else(|| prefix.into())
    }
    pub(super) unsafe fn track_visible(&mut self, c: Candidate) -> Result<(), String> {
        let source_handle = c.handle;
        if let Some(p) = self
            .previews
            .iter_mut()
            .find(|p| p.source.handle == c.handle)
        {
            self.session.managed(c.handle)?;
            if p.parking.is_some() {
                return Err("Window is still being parked; try again after it finishes".into());
            }
            p.presented = true;
            p.state = "Shown".into();
            return Ok(());
        }
        if self.previews.len() >= crate::model::MAX_MANAGED {
            return Err("Sidebar capacity reached".into());
        }
        if !self.hotkey || !self.session.healthy() {
            return Err("Recovery unavailable; cannot manage windows".into());
        }
        let thumbnail = Renderer::create(self.backend, self.window, platform::hwnd(c.handle))?;
        let chrome = crate::cards::Chrome::new(self.window, platform::hwnd(c.handle), self.font)?;
        if self.dock.is_none() {
            self.dock = Some(crate::dock::Dock::new(self.window)?);
            self.place_dock()?;
        }
        self.session.track(platform::hwnd(c.handle))?;
        let identity = self.session.managed(c.handle)?;
        self.previews.push(Preview {
            custom_scope: None,
            source: c,
            chrome,
            parking: None,
            presented: true,
            latest_placement: Some(identity.clone()),
            identity: Some(identity),
            thumbnail,
            state: "Shown".into(),
        });
        self.adopt_app_layout(source_handle);
        Ok(())
    }
    unsafe fn workspace_group(
        &mut self,
        name: &str,
        windows: &[OpenWindow],
        selected: &[usize],
    ) -> Result<(), String> {
        let id = self.groups.create(name)?;
        let mut added = 0;
        let mut errors = Vec::new();
        for i in selected {
            if let Some(w) = windows.get(*i) {
                if !w.still_open() {
                    errors.push("A selected window closed or changed state".to_string());
                    continue;
                }
                match self
                    .track_visible(w.candidate.clone())
                    .and_then(|_| self.groups.assign(w.candidate.handle, id))
                {
                    Ok(()) => added += 1,
                    Err(e) => errors.push(e),
                }
            }
        }
        if added > 0 {
            let focus = self
                .active
                .filter(|h| self.groups.of(*h) == Some(id))
                .or_else(|| {
                    self.previews
                        .iter()
                        .find(|p| self.groups.of(p.source.handle) == Some(id))
                        .map(|p| p.source.handle)
                });
            self.groups.group_mut(id)?.last_focus = focus;
            self.active_group = Some(id);
            self.active = focus;
        }
        self.notice = if errors.is_empty() {
            format!("Created group with {added} windows. Layouts unchanged.")
        } else {
            format!(
                "Added {added} windows; {} could not join. {}",
                errors.len(),
                errors[0]
            )
        };
        Ok(())
    }
    unsafe fn remove_group(&mut self, id: crate::groups::Id) -> Result<(), String> {
        self.groups.group(id)?;
        let members = self.members(id);
        let mut errors = Vec::new();
        for handle in members {
            if let Some(index) = self.previews.iter().position(|p| p.source.handle == handle) {
                if let Err(e) = self.remove_card(index) {
                    errors.push(e);
                }
            }
        }
        if errors.is_empty() {
            self.groups.dissolve(id);
            if self.active_group == Some(id) {
                self.active_group = None;
            }
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}
pub(super) unsafe fn handle(
    ptr: *const RefCell<App>,
    owner: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> bool {
    if msg == WM_COMMAND && w & 0xffff == VIEW {
        return view_menu(ptr, owner, l as HWND);
    }
    if !(msg == WM_CONTEXTMENU
        || (msg == WM_COMMAND && matches!(w & 0xffff, GROUPS | CARD_MENU | GROUP_MENU)))
    {
        return false;
    }
    let prepared = (|| {
        let app = (*ptr).try_borrow().ok()?;
        let source = if msg == WM_COMMAND {
            l as HWND
        } else {
            w as HWND
        };
        let mut point = POINT {
            x: (l as u16) as i16 as i32,
            y: ((l >> 16) as u16) as i16 as i32,
        };
        if msg == WM_COMMAND {
            let mut r = RECT::default();
            GetWindowRect(source, &mut r);
            point = POINT {
                x: r.left,
                y: r.bottom,
            };
        }
        if msg == WM_CONTEXTMENU && l == -1 {
            let a = app.card_area(app.selected);
            point = POINT { x: a[0], y: a[1] };
            ClientToScreen(owner, &mut point);
        }
        let target = if msg == WM_COMMAND && w & 0xffff == GROUPS {
            Some(Target::Global)
        } else if let Some(p) = app
            .previews
            .iter()
            .find(|p| p.chrome.menu.handle == source || p.chrome.button == source)
        {
            Some(Target::Window(p.source.handle))
        } else if let Some((id, _)) = app.group_controls.iter().find(|(_, c)| {
            [
                c.toggle.handle,
                c.activate.handle,
                c.park.handle,
                c.menu.handle,
            ]
            .contains(&source)
        }) {
            Some(Target::Group(*id))
        } else if msg == WM_CONTEXTMENU {
            let mut client = point;
            ScreenToClient(owner, &mut client);
            app.previews
                .iter()
                .enumerate()
                .find(|(i, _)| {
                    let a = app.card_area(*i);
                    client.y >= app.viewport()[1]
                        && client.x >= a[0]
                        && client.x < a[2]
                        && client.y >= a[1]
                        && client.y < a[3]
                })
                .map(|(_, p)| Target::Window(p.source.handle))
                .or(Some(Target::Global))
        } else {
            None
        }?;
        let groups = app
            .groups
            .groups
            .iter()
            .map(|g| (g.id, g.name.clone()))
            .collect::<Vec<_>>();
        let items = match target {
            Target::Global => vec![
                Item::Action(1, "New custom group…".into(), false),
                Item::Action(3, "Group open windows…".into(), false),
            ],
            Target::Window(h) => {
                let mut items = vec![Item::Action(1, "New group with this window…".into(), false)];
                if !groups.is_empty() {
                    items.push(Item::Submenu(
                        "Move to group".into(),
                        groups
                            .iter()
                            .enumerate()
                            .map(|(i, (id, name))| {
                                Item::Action(
                                    3000 + i as u32,
                                    name.clone(),
                                    app.groups.of(h) == Some(*id),
                                )
                            })
                            .collect(),
                    ));
                }
                if app.groups.of(h).is_some() {
                    items.push(Item::Separator);
                    items.push(Item::Action(2, "Ungroup (keep in sidebar)".into(), false));
                }
                items
            }
            Target::Group(_) => vec![
                Item::Action(4, "Rename group…".into(), false),
                Item::Action(5, "Ungroup all (keep windows managed)".into(), false),
                Item::Separator,
                Item::Action(6, "Restore windows and remove group".into(), false),
            ],
        };
        Some((target, groups, items, point))
    })();
    let Some((target, groups, items, point)) = prepared else {
        return true;
    };
    let choice = match crate::dialogs::popup(owner, &items, point) {
        Ok(c) => c,
        Err(e) => {
            if let Ok(mut a) = (*ptr).try_borrow_mut() {
                a.show_error(e);
            }
            return true;
        }
    };
    if choice == 0 || IsWindow(owner) == 0 {
        return true;
    }
    // Prompt and popup message loops run here, with no RefCell<App> guard alive.
    let answer = if choice == 1 || choice == 4 {
        let initial = {
            let app = (*ptr).borrow();
            if let Target::Group(id) = target {
                app.groups
                    .group(id)
                    .map(|g| g.name.clone())
                    .unwrap_or_default()
            } else {
                app.suggested_group_name("Group")
            }
        };
        match crate::dialogs::prompt(
            owner,
            if choice == 4 {
                "Rename group"
            } else {
                "Create custom group"
            },
            &initial,
            None,
        ) {
            Ok(Some(a)) => Some(a),
            Ok(None) => return true,
            Err(e) => {
                if let Ok(mut a) = (*ptr).try_borrow_mut() {
                    a.show_error(e);
                }
                return true;
            }
        }
    } else {
        None
    };
    if choice == 3 {
        let windows = open_windows();
        if windows.is_empty() {
            if let Ok(mut a) = (*ptr).try_borrow_mut() {
                a.show_error("No eligible open windows are currently on the desktop".into());
            }
            return true;
        }
        let labels = windows
            .iter()
            .map(|w| w.candidate.title.clone())
            .collect::<Vec<_>>();
        let initial = (*ptr).borrow().suggested_group_name("Workspace");
        let answer = crate::dialogs::prompt(
            owner,
            "Group open windows — review selection",
            &initial,
            Some(&labels),
        );
        if IsWindow(owner) == 0 {
            return true;
        }
        if let Ok(mut app) = (*ptr).try_borrow_mut() {
            match answer {
                Ok(Some(a)) => {
                    if let Err(e) = app.workspace_group(&a.name, &windows, &a.selected) {
                        app.notice = e;
                    }
                    app.layout();
                }
                Ok(None) => {}
                Err(e) => app.show_error(e),
            }
        }
        return true;
    }
    if IsWindow(owner) == 0 {
        return true;
    }
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        let result = (|| -> Result<(), String> {
            match choice {
                1 => {
                    if let Target::Window(h) = target {
                        app.session.managed(h)?;
                    }
                    let id = app.groups.create(&answer.as_ref().unwrap().name)?;
                    if let Target::Window(h) = target {
                        app.groups.assign(h, id)?;
                    }
                }
                2 => {
                    if let Target::Window(h) = target {
                        app.groups.unassign(h);
                    }
                }
                4 => {
                    if let Target::Group(id) = target {
                        app.groups.rename(id, &answer.as_ref().unwrap().name)?;
                    }
                }
                5 => {
                    if let Target::Group(id) = target {
                        app.groups.dissolve(id);
                    }
                }
                6 => {
                    if let Target::Group(id) = target {
                        app.remove_group(id)?;
                    }
                }
                c if c >= 3000 => {
                    if let (Target::Window(h), Some((id, _))) =
                        (target, groups.get((c - 3000) as usize))
                    {
                        app.session.managed(h)?;
                        app.groups.assign(h, *id)?;
                    }
                }
                _ => {}
            }
            Ok(())
        })();
        app.active_group = app.active.and_then(|h| app.groups.of(h));
        app.notice = match result {
            Ok(()) => {
                if choice == 6 {
                    "Group removed; windows restored.".into()
                } else {
                    "Group updated.".into()
                }
            }
            Err(e) => e,
        };
        app.layout();
    }
    true
}

/// Layout candidates share window behavior; no source is moved by this menu.
unsafe fn view_menu(ptr: *const RefCell<App>, owner: HWND, button: HWND) -> bool {
    let items = {
        let Ok(app) = (*ptr).try_borrow() else {
            return true;
        };
        let mut items = vec![
            Item::Action(
                11,
                "By application".into(),
                app.view == crate::groups::View::Applications,
            ),
            Item::Action(
                12,
                "All windows".into(),
                app.view == crate::groups::View::Flat,
            ),
            Item::Separator,
            Item::Action(
                21,
                "Preview cards".into(),
                app.density == crate::groups::Density::Preview,
            ),
            Item::Action(
                22,
                "Compact previews".into(),
                app.density == crate::groups::Density::Compact,
            ),
            Item::Action(
                23,
                "Titles only".into(),
                app.density == crate::groups::Density::Titles,
            ),
        ];
        if app.view == crate::groups::View::Applications {
            items.push(Item::Separator);
            items.push(Item::Action(31, "Expand all applications".into(), false));
            items.push(Item::Action(32, "Collapse all applications".into(), false));
        }
        items
    };
    let mut r = RECT::default();
    GetWindowRect(button, &mut r);
    let choice = crate::dialogs::popup(
        owner,
        &items,
        POINT {
            x: r.left,
            y: r.bottom,
        },
    );
    if IsWindow(owner) == 0 {
        return true;
    }
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        match choice {
            Ok(0) => return true,
            Ok(11) => app.view = crate::groups::View::Applications,
            Ok(12) => app.view = crate::groups::View::Flat,
            Ok(21) => app.density = crate::groups::Density::Preview,
            Ok(22) => app.density = crate::groups::Density::Compact,
            Ok(23) => app.density = crate::groups::Density::Titles,
            Ok(31) => app.groups.collapsed_apps.clear(),
            Ok(32) => {
                app.groups.collapsed_apps = app
                    .previews
                    .iter()
                    .filter(|p| app.groups.of(p.source.handle).is_none())
                    .map(|p| p.chrome.app_key.clone())
                    .collect()
            }
            Ok(_) => return true,
            Err(e) => {
                app.show_error(e);
                return true;
            }
        }
        app.scroll = 0;
        if app.backend == Backend::Wgc && app.density.has_preview() {
            SetTimer(owner, 2, 100, None);
        } else {
            KillTimer(owner, 2);
        }
        app.notice = format!(
            "{} · {}",
            if app.view == crate::groups::View::Applications {
                "By application"
            } else {
                "All windows"
            },
            app.density.label()
        );
        app.layout();
    }
    true
}
