//! Lean application tiles and the app-only interaction policy.
use super::*;
use crate::spatial_model::{self, Member, Rect, Scene};

pub(super) struct Tile {
    pub key: String,
    pub area: Rect,
    canvas: Rect,
    scene: Scene,
}
impl App {
    pub(super) fn tile_contains(&self, key: &str, handle: u64) -> bool {
        if let Some(id) = crate::custom_groups::id(key) {
            self.custom_groups.group(id).is_ok_and(|g| {
                g.entries.iter().any(|e| {
                    e.layout.hwnd == handle
                        && self.previews.iter().any(|p| {
                            p.source.handle == handle
                                && p.identity.as_ref().is_some_and(|w| {
                                    e.matches(w) && unsafe { super::custom_ui::marker_matches(e) }
                                })
                        })
                })
            })
        } else {
            self.previews
                .iter()
                .any(|p| p.source.handle == handle && p.chrome.app_key == key)
        }
    }
    pub(super) fn app_monitors(&self) -> Vec<Rect> {
        self.monitors
            .iter()
            .map(|m| [m.bounds.left, m.bounds.top, m.bounds.right, m.bounds.bottom])
            .collect()
    }
    pub(super) unsafe fn app_members(&self, key: &str) -> Vec<Member> {
        if let Some(id) = crate::custom_groups::id(key) {
            return self.custom_members(id);
        }
        let focus = self.app_focus.get(key).copied().or_else(|| {
            self.active.filter(|h| {
                self.previews
                    .iter()
                    .any(|p| p.source.handle == *h && p.custom_scope.is_none())
            })
        });
        let mut members = self
            .previews
            .iter()
            .filter(|p| p.chrome.app_key == key)
            .filter_map(|p| {
                if p.identity
                    .as_ref()
                    .is_some_and(|w| !platform::same_window(w))
                {
                    return None;
                }
                let app_entry = self.app_entry(p.source.handle);
                let saved = if p.custom_scope.is_some() {
                    app_entry
                        .as_ref()
                        .map(|e| &e.layout)
                        .or(p.identity.as_ref())
                } else {
                    p.latest_placement.as_ref().or(p.identity.as_ref())
                };
                let mut frame = saved
                    .and_then(|w| w.frame.or(w.normal_screen))
                    .unwrap_or([0, 0, 800, 600]);
                let h = platform::hwnd(p.source.handle);
                let mut current = RECT::default();
                if p.custom_scope.is_none()
                    && p.parking.is_none()
                    && IsIconic(h) == 0
                    && IsWindowVisible(h) != 0
                    && GetWindowRect(h, &mut current) != 0
                    && !MonitorFromRect(&current, MONITOR_DEFAULTTONULL).is_null()
                {
                    frame = [current.left, current.top, current.right, current.bottom];
                }
                Some(Member {
                    app_rule: None,
                    closed: false,
                    handle: p.source.handle,
                    token: p.chrome.token,
                    title: p.source.title.clone(),
                    frame,
                    focused: focus == Some(p.source.handle),
                    ready: p.parking.is_none(),
                })
            })
            .collect::<Vec<_>>();
        members.sort_by_key(|m| m.focused);
        members
    }
    pub(super) fn tile_for_preview(&self, index: usize) -> Rect {
        self.previews
            .get(index)
            .and_then(|p| self.tiles.iter().find(|t| t.key == p.chrome.app_key))
            .map(|t| t.area)
            .unwrap_or([0, -10000, 0, -9990])
    }
    pub(super) fn tile_at(&self, x: i32, y: i32) -> Option<String> {
        let v = self.viewport();
        if y < v[1] || y >= v[3] {
            return None;
        }
        self.tiles
            .iter()
            .find(|t| spatial_model::contains(t.area, x, y))
            .map(|t| t.key.clone())
    }
    pub(super) unsafe fn sidebar_unavailable_at(&self, x: i32, y: i32) -> bool {
        self.tiles.iter().any(|tile| {
            if let Some(id) = crate::custom_groups::id(&tile.key) {
                if !spatial_model::contains(self.viewport(), x, y)
                    || !spatial_model::contains(tile.canvas, x, y)
                {
                    return false;
                }
                if let Some(handle) = spatial_model::hit(&tile.scene.windows, x, y) {
                    return self
                        .custom_members(id)
                        .iter()
                        .any(|m| m.handle == handle && !m.available());
                }
            }
            false
        })
    }
    pub(super) fn sidebar_preview_at(&self, x: i32, y: i32) -> Option<(u64, u64)> {
        self.tiles.iter().find_map(|tile| {
            match spatial_model::sidebar_hit(
                tile.area,
                tile.canvas,
                self.viewport(),
                &tile.scene.windows,
                x,
                y,
            ) {
                Some(spatial_model::SidebarTarget::Window(handle)) => self
                    .previews
                    .iter()
                    .find(|p| {
                        p.source.handle == handle
                            && p.parking.is_none()
                            && self.tile_contains(&tile.key, handle)
                    })
                    .map(|p| (handle, p.chrome.token)),
                _ => None,
            }
        })
    }
    pub(super) unsafe fn set_sidebar_hover(&mut self, target: Option<(u64, u64)>) {
        if self.sidebar_hover != target {
            self.sidebar_hover = target;
            self.peek_hover_changed();
            InvalidateRect(self.window, null(), 0);
        }
    }
    pub(super) unsafe fn refresh_sidebar_hover(&mut self) {
        if !self.app_mode {
            return;
        }
        let mut p = POINT::default();
        let target = if GetCursorPos(&mut p) != 0 && WindowFromPoint(p) == self.window {
            ScreenToClient(self.window, &mut p);
            self.sidebar_preview_at(p.x, p.y)
        } else {
            None
        };
        self.set_sidebar_hover(target);
    }
    pub(super) unsafe fn update_desktop_button(&mut self) {
        self.desktop_gate.observe(self.previews.len());
        let eligible = self.desktop_gate.eligible(
            self.previews.len(),
            self.pending_minimize.len(),
            self.tracking.enabled() && self.hotkey && self.session.healthy(),
        );
        let enabled = eligible && self.has_collectible_windows();
        EnableWindow(self.control(SHOW_DESKTOP), enabled.into());
        if let Some(b) = &self.desktop_button {
            b.hint(self.desktop_gate.hint(
                self.previews.len(),
                self.pending_minimize.len(),
                self.tracking.enabled() && self.hotkey && self.session.healthy(),
                enabled,
            ));
        }
    }
    pub(super) unsafe fn layout_app_tiles(&mut self) {
        self.custom_buttons
            .retain(|id, _| self.custom_groups.group(*id).is_ok());
        if self.auto_hide.hidden {
            for button in self.custom_buttons.values() {
                button.hide();
            }
            self.custom_renderers.clear();
            for (_, h) in &self.controls {
                ShowWindow(*h, SW_HIDE);
            }
            for b in self.app_controls.values() {
                b.hide();
            }
            if let Some(b) = &self.auto_hide_button {
                b.hide();
            }
            for g in self.group_controls.values() {
                g.hide();
            }
            for p in &self.previews {
                p.chrome.layout([0, -10000, 1, -9990], [0; 4]);
                p.chrome.menu.hide();
                p.thumbnail.layout([0; 4], [0; 4]);
            }
            self.tiles.clear();
            self.update_desktop_button();
            InvalidateRect(self.window, null(), 0);
            return;
        }
        let mut apps = std::collections::BTreeMap::new();
        for p in &self.previews {
            apps.entry((p.chrome.app_name.to_lowercase(), p.chrome.app_key.clone()))
                .or_insert((p.chrome.app_name.clone(), Vec::new()))
                .1
                .push(p.source.handle);
        }
        for (i, g) in self
            .custom_groups
            .ordered(self.active_custom)
            .into_iter()
            .enumerate()
        {
            apps.insert(
                (format!("\0{i:03}"), crate::custom_groups::key(g.id)),
                (
                    format!("Group · {}", g.name),
                    g.entries.iter().map(|e| e.layout.hwnd).collect(),
                ),
            );
        }
        let live = apps
            .keys()
            .map(|(_, key)| key.clone())
            .collect::<std::collections::HashSet<_>>();
        self.app_controls.retain(|key, _| live.contains(key));
        self.mini_order.retain(|key, _| live.contains(key));
        self.custom_renderers
            .retain(|(key, _, _), _| live.contains(key));
        self.app_focus.retain(|key, h| {
            live.contains(key) && self.previews.iter().any(|p| p.source.handle == *h)
        });
        let v = self.viewport();
        let metrics = self.sidebar_metrics();
        let rail = self.sidebar_mode == crate::sidebar_layout::Mode::Icons;
        let group_count = self.custom_groups.groups.len();
        let active_gap =
            if self.custom_groups.active_first() && self.active_custom.is_some() && group_count > 1
            {
                self.px(10)
            } else {
                0
            };
        let section_gap = if group_count > 0 && apps.len() > group_count {
            self.px(16)
        } else {
            0
        };
        let height = self.px(apps.len() as i32 * metrics.step) + active_gap + section_gap;
        self.scroll = self.scroll.clamp(0, (height - (v[3] - v[1]).max(0)).max(0));
        let info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: (height - 1).max(0),
            nPage: (v[3] - v[1]).max(0) as u32,
            nPos: self.scroll,
            ..Default::default()
        };
        SetScrollInfo(self.window, SB_VERT, &info, 1);
        for id in [AUTO, RESTORE_ALL] {
            ShowWindow(self.control(id), SW_HIDE);
        }
        ShowWindow(self.control(DIAGNOSTICS), SW_SHOWNA);
        SetWindowTextW(self.control(DIAGNOSTICS), wide("Menu").as_ptr());
        MoveWindow(
            self.control(DIAGNOSTICS),
            self.px(if rail { 2 } else { 6 }),
            self.px(10),
            self.px(24),
            self.px(28),
            1,
        );
        if let Some(b) = &self.auto_hide_button {
            b.label(if self.auto_hide.enabled {
                "Disable auto-hide (on)"
            } else {
                "Enable auto-hide (off)"
            });
            if self.auto_hide.enabled {
                SetPropW(
                    b.handle,
                    windows_sys::core::w!("StageManager.AutoHideEnabled"),
                    1usize as HANDLE,
                );
            } else {
                RemovePropW(
                    b.handle,
                    windows_sys::core::w!("StageManager.AutoHideEnabled"),
                );
            }
            let x = self.px(if rail { 28 } else { 36 });
            b.layout(
                [
                    x,
                    self.px(10),
                    x + self.px(if rail { 24 } else { 28 }),
                    self.px(38),
                ],
                [0, 0, v[2], self.px(84)],
            );
        }
        let all = crate::sidebar_layout::add_all_layout(
            self.sidebar_mode,
            (v[2] as f64 / self.scale).round() as i32,
        );
        if let Some(b) = &self.desktop_button {
            b.label(if all.short {
                "+ All"
            } else {
                "Add all windows"
            });
            b.layout(
                all.rect.map(|n| self.px(n)),
                [0, 0, v[2], self.px(self.sidebar_metrics().header)],
            );
        }
        if let Some(button) = &self.new_group_button {
            let layout = crate::sidebar_layout::new_group_layout(
                self.sidebar_mode,
                (v[2] as f64 / self.scale).round() as i32,
            );
            if layout.icon_only {
                SetPropW(
                    button.handle,
                    windows_sys::core::w!("StageManager.IconOnly"),
                    1usize as HANDLE,
                );
            } else {
                RemovePropW(
                    button.handle,
                    windows_sys::core::w!("StageManager.IconOnly"),
                );
            }
            button.layout(
                layout.rect.map(|n| self.px(n)),
                [0, 0, v[2], self.px(self.sidebar_metrics().header)],
            );
        }
        self.layout_view_desktop(v);
        self.update_desktop_button();
        for id in [VIEW, GROUPS] {
            ShowWindow(self.control(id), SW_HIDE);
        }
        for g in self.group_controls.values() {
            g.hide();
        }
        for p in &self.previews {
            p.chrome.layout([0, -10000, 1, -9990], v);
            p.chrome.menu.hide();
        }

        let mut tiles = Vec::new();
        let mut rendered = std::collections::HashSet::new();
        let mut custom_visible = std::collections::HashSet::new();
        for (index, ((_, key), (name, handles))) in apps.into_iter().enumerate() {
            let top = v[1] + self.px(index as i32 * metrics.step) - self.scroll
                + if index > 0 { active_gap } else { 0 }
                + if index >= group_count { section_gap } else { 0 };
            let margin = self.px(if rail { 2 } else { 6 });
            let a = [margin, top, v[2] - margin, top + self.px(metrics.body)];
            let canvas = [
                a[0] + self.px(8),
                a[1] + self.px(42),
                a[2] - self.px(8),
                a[3] - self.px(8),
            ];
            let group_id = crate::custom_groups::id(&key);
            let members = self.app_members(&key);
            let mut scene = if rail {
                Scene {
                    monitors: vec![],
                    windows: vec![],
                }
            } else {
                crate::sidebar_layout::fit_app(&members, canvas)
            };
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
            let shown = self
                .previews
                .iter()
                .filter(|p| handles.contains(&p.source.handle) && p.presented)
                .count();
            let active = if let Some(id) = group_id {
                self.active_custom == Some(id)
            } else {
                self.active_app.as_ref() == Some(&key) && shown > 0
            };
            let label = if crate::custom_groups::id(&key).is_some() {
                let available = members.iter().filter(|m| m.token != 0).count();
                format!("{name} · {available}/{} available", handles.len())
            } else if shown > 0 && shown < handles.len() {
                format!("{name} · {shown}/{} shown", handles.len())
            } else {
                format!("{name} · {} windows", handles.len())
            };
            let button = &self.app_controls[&key];
            button.label(&label);
            if let Some(id) = group_id {
                let title = self
                    .custom_groups
                    .group(id)
                    .map(|g| g.name.as_str())
                    .unwrap_or(&name);
                let available = members.iter().filter(|m| m.available()).count();
                let details = format!(
                    "{available}/{} windows available\nClick to open · Right-click for overview{}",
                    handles.len(),
                    if self.custom_groups.order == crate::custom_groups::Order::Manual {
                        "\nDrag to reorder"
                    } else {
                        ""
                    }
                );
                button.group_hint(title, &details);
            } else {
                let details = format!(
                    "{} windows · {shown} shown\nClick to open app · Right-click for overview",
                    handles.len()
                );
                button.group_hint(&name, &details);
            }
            button.rail(
                if rail && group_id.is_none() {
                    self.previews
                        .iter()
                        .find(|p| handles.contains(&p.source.handle))
                        .map(|p| (p.chrome.token, p.chrome.icon_handle()))
                } else {
                    None
                },
                handles.len(),
                active,
            );
            if group_id.is_some() {
                button.group_rail(rail, handles.len(), active);
            }
            button.layout(
                if rail {
                    a
                } else {
                    [
                        a[0] + self.px(40),
                        a[1] + self.px(4),
                        a[2] - self.px(if group_id.is_some() { 38 } else { 6 }),
                        a[1] + self.px(34),
                    ]
                },
                v,
            );
            if let Some(id) = group_id {
                if !self.custom_buttons.contains_key(&id) {
                    if let Ok(button) =
                        crate::sections::Button::new(self.window, CUSTOM_GROUP_MENU, "⋯", self.font)
                    {
                        button.hint("Group actions: Edit members, Park group, Rename, Delete");
                        self.custom_buttons.insert(id, button);
                    }
                }
                if let Some(menu) = self.custom_buttons.get(&id) {
                    menu.layout(
                        if rail {
                            [
                                a[2] - self.px(22),
                                a[1] + self.px(2),
                                a[2] - self.px(2),
                                a[1] + self.px(24),
                            ]
                        } else {
                            [
                                a[2] - self.px(34),
                                a[1] + self.px(4),
                                a[2] - self.px(6),
                                a[1] + self.px(34),
                            ]
                        },
                        v,
                    );
                }
            }
            let order = members
                .iter()
                .map(|m| (m.handle, m.token, m.ready))
                .collect::<Vec<_>>();
            if crate::custom_groups::id(&key).is_none()
                && !rail
                && self.backend == Backend::Dwm
                && self.mini_order.get(&key) != Some(&order)
            {
                // Rebuild only when membership/readiness/focus order changes, never on hover.
                // Register in the same order used for drawing and reverse-order hit testing.
                let renderers = members
                    .iter()
                    .map(|m| {
                        Renderer::create(self.backend, self.window, platform::hwnd(m.handle))
                            .map(|r| (m.handle, r))
                    })
                    .collect::<Result<Vec<_>, _>>();
                match renderers {
                    Ok(renderers) => {
                        for (handle, renderer) in renderers {
                            if let Some(p) =
                                self.previews.iter_mut().find(|p| p.source.handle == handle)
                            {
                                p.thumbnail = renderer;
                            }
                        }
                        self.mini_order.insert(key.clone(), order);
                    }
                    Err(error) => {
                        // No clickable preview if its native stacking order cannot be established.
                        scene.windows.clear();
                        self.notice = error;
                    }
                }
            }
            let clip = spatial_model::intersection(canvas, v);
            for (handle, r) in &scene.windows {
                if crate::custom_groups::id(&key).is_some() {
                    if let Some(m) = members.iter().find(|m| m.handle == *handle && m.ready) {
                        let slot = (key.clone(), *handle, m.token);
                        if clip[2] > clip[0] && clip[3] > clip[1] {
                            if !self.custom_renderers.contains_key(&slot) {
                                if let Ok(renderer) = Renderer::create(
                                    self.backend,
                                    self.window,
                                    platform::hwnd(*handle),
                                ) {
                                    self.custom_renderers.insert(slot.clone(), renderer);
                                }
                            }
                            if let Some(renderer) = self.custom_renderers.get(&slot) {
                                renderer.layout([r[0] + 3, r[1] + 3, r[2] - 3, r[3] - 3], clip);
                                custom_visible.insert(slot);
                            }
                        }
                    }
                    continue;
                }
                rendered.insert(*handle);
                if let Some(p) = self.previews.iter().find(|p| p.source.handle == *handle) {
                    p.thumbnail.layout(
                        [r[0] + 3, r[1] + 3, r[2] - 3, r[3] - 3],
                        if p.parking.is_none() { clip } else { [0; 4] },
                    );
                }
            }
            tiles.push(Tile {
                key,
                area: a,
                canvas,
                scene,
            });
        }
        for p in &self.previews {
            if !rendered.contains(&p.source.handle) {
                p.thumbnail.layout([0; 4], [0; 4]);
            }
        }
        self.custom_renderers
            .retain(|slot, _| custom_visible.contains(slot));
        self.tiles = tiles;
        self.refresh_sidebar_hover();
        if self.active_app.as_ref().is_some_and(|key| {
            !self
                .previews
                .iter()
                .any(|p| p.presented && self.tile_contains(key, p.source.handle))
        }) {
            self.active_app = None;
        }
        self.sync_diagnostics();
        self.sync_overview();
        InvalidateRect(self.window, null(), 0);
    }
    pub(super) unsafe fn paint_app_tiles(&self) {
        let paint = self.visuals.begin();
        let dc = paint.dc;
        let mut client = RECT::default();
        GetClientRect(self.window, &mut client);
        if self.auto_hide.hidden {
            let edge = RECT {
                left: 0,
                top: 0,
                right: client.right,
                bottom: client.bottom,
            };
            paint.edge_hint(edge);
            paint.finish();
            return;
        }
        paint.sidebar_frame(client);
        // Header text/buttons keep their outlines over the shared panel fill.
        SetTextColor(dc, self.visuals.text());
        SelectObject(dc, self.font);
        SetBkMode(dc, TRANSPARENT as i32);
        let draw = |text: &str, a: Rect, flags: u32| {
            paint.text(
                text,
                RECT {
                    left: a[0],
                    top: a[1],
                    right: a[2],
                    bottom: a[3],
                },
                flags | DT_NOPREFIX,
                self.visuals.text(),
            );
        };
        let hovered = self.sidebar_hover.and_then(|(handle, token)| {
            self.previews.iter().find(|p| {
                p.source.handle == handle && p.chrome.token == token && p.parking.is_none()
            })
        });
        let title = hovered
            .map(|p| format!("Window: {}", p.source.title))
            .unwrap_or_else(|| {
                format!(
                    "{} apps · {} windows{}",
                    self.tiles
                        .iter()
                        .filter(|t| crate::custom_groups::id(&t.key).is_none())
                        .count(),
                    self.previews.len(),
                    if self.tracking.enabled() {
                        ""
                    } else {
                        " · Paused"
                    }
                )
            });
        let title = if let Some(group) = self
            .active_custom
            .and_then(|id| self.custom_groups.group(id).ok())
        {
            format!("Group: {}", group.name)
        } else {
            title
        };
        let title = if self.updates.offer.is_some() {
            format!("Update available · {title}")
        } else {
            title
        };
        if crate::sidebar_layout::add_all_layout(
            self.sidebar_mode,
            (client.right as f64 / self.scale).round() as i32,
        )
        .show_counts
        {
            draw(
                &title,
                [
                    self.px(14),
                    self.px(46),
                    client.right - self.px(44),
                    self.px(68),
                ],
                DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        let v = self.viewport();
        let saved = SaveDC(dc);
        IntersectClipRect(dc, v[0], v[1], v[2], v[3]);
        if self.tiles.is_empty() && self.sidebar_mode != crate::sidebar_layout::Mode::Icons {
            let empty = RECT {
                left: self.px(10),
                top: v[1],
                right: v[2] - self.px(10),
                bottom: v[3],
            };
            let mut backing = empty;
            backing.bottom = (backing.top + self.px(140)).min(backing.bottom);
            paint.backing(backing, self.visuals.panel());
            draw("Use Add all windows, or minimize an app to add it here.\n\nClick a tile to open its windows. Right-click for a spatial overview. Manual Add is in Diagnostics.",[self.px(16),v[1]+self.px(16),v[2]-self.px(16),v[3]],DT_WORDBREAK);
        }
        if let Some(first) = self.tiles.first() {
            if self.custom_groups.active_first()
                && self.active_custom.is_some()
                && self.custom_groups.groups.len() > 1
            {
                let y = first.area[3] + self.px(5);
                paint.frame(
                    RECT {
                        left: self.px(8),
                        top: y,
                        right: client.right - self.px(8),
                        bottom: y + 1,
                    },
                    self.visuals.accent(),
                );
            }
        }
        if !self.custom_groups.groups.is_empty() {
            if let Some(app) = self
                .tiles
                .iter()
                .find(|t| crate::custom_groups::id(&t.key).is_none())
            {
                let y = app.area[1] - self.px(8);
                paint.frame(
                    RECT {
                        left: self.px(8),
                        top: y,
                        right: client.right - self.px(8),
                        bottom: y + 1,
                    },
                    self.visuals.border(),
                );
            }
        }
        for t in &self.tiles {
            let a = t.area;
            if a[3] <= v[1] || a[1] >= v[3] {
                continue;
            }
            let active = self.active_custom == crate::custom_groups::id(&t.key)
                && self.active_custom.is_some()
                || self.active_app.as_ref() == Some(&t.key)
                    && self
                        .previews
                        .iter()
                        .any(|p| p.presented && self.tile_contains(&t.key, p.source.handle));
            let r = RECT {
                left: a[0],
                top: a[1],
                right: a[2],
                bottom: a[3],
            };
            if self.sidebar_mode == crate::sidebar_layout::Mode::Icons {
                continue;
            }
            paint.surface(r, self.visuals.panel());
            paint.backing(
                RECT {
                    left: a[0] + self.px(40),
                    top: a[1] + self.px(4),
                    right: a[2] - self.px(6),
                    bottom: a[1] + self.px(34),
                },
                self.visuals.panel(),
            );
            if active {
                paint.active_marker(
                    r,
                    GetDpiForWindow(self.window).max(96),
                    self.visuals.accent(),
                );
            }
            if crate::custom_groups::id(&t.key).is_some() {
                let icon = RECT {
                    left: a[0] + self.px(7),
                    top: a[1] + self.px(6),
                    right: a[0] + self.px(35),
                    bottom: a[1] + self.px(34),
                };
                paint.opaque(icon, self.visuals.panel());
                crate::group_icon::draw(dc, icon, self.visuals.text(), false);
            } else if let Some(p) = self
                .previews
                .iter()
                .find(|p| self.tile_contains(&t.key, p.source.handle))
            {
                let icon = RECT {
                    left: a[0] + self.px(7),
                    top: a[1] + self.px(6),
                    right: a[0] + self.px(35),
                    bottom: a[1] + self.px(34),
                };
                paint.opaque(icon, self.visuals.panel());
                p.chrome
                    .draw_icon(dc, a[0] + self.px(8), a[1] + self.px(7), self.px(26));
            }
            let clip = spatial_model::intersection(t.canvas, v);
            let local = SaveDC(dc);
            IntersectClipRect(dc, clip[0], clip[1], clip[2], clip[3]);
            for m in &t.scene.monitors {
                let r = RECT {
                    left: m[0],
                    top: m[1],
                    right: m[2],
                    bottom: m[3],
                };
                paint.frame(r, self.visuals.border());
            }
            for (h, r) in &t.scene.windows {
                let border = RECT {
                    left: r[0],
                    top: r[1],
                    right: r[2],
                    bottom: r[3],
                };
                paint.opaque(border, self.visuals.panel());
                if let Some(label) = crate::custom_groups::id(&t.key).and_then(|id| {
                    self.custom_members(id)
                        .into_iter()
                        .find(|m| m.handle == *h && !m.available())
                        .map(|m| m.title)
                }) {
                    paint.placeholder(border, &label);
                    continue;
                }
                let selected = hovered.is_some_and(|p| p.source.handle == *h);
                paint.frame(
                    border,
                    if selected {
                        self.visuals.accent()
                    } else {
                        self.visuals.border()
                    },
                );
                if let Some(p) = self.previews.iter().find(|p| p.source.handle == *h) {
                    if let Some(renderer) =
                        self.custom_renderers
                            .get(&(t.key.clone(), *h, p.chrome.token))
                    {
                        renderer.paint(dc, [r[0] + 3, r[1] + 3, r[2] - 3, r[3] - 3]);
                    } else if crate::custom_groups::id(&t.key).is_none() && p.parking.is_none() {
                        p.thumbnail
                            .paint(dc, [r[0] + 3, r[1] + 3, r[2] - 3, r[3] - 3]);
                    }
                }
            }
            RestoreDC(dc, local);
        }
        self.paint_group_drop(&paint);
        RestoreDC(dc, saved);
        paint.finish();
    }
    pub(super) unsafe fn activate_app(
        &mut self,
        key: &str,
        requested: Option<u64>,
    ) -> Result<(), String> {
        if self.excluded_apps.contains(key) {
            return Err(crate::app_exclusions::BLOCKED.into());
        }
        if let Some(id) = crate::custom_groups::id(key) {
            return self.open_custom(id, requested);
        }
        self.cancel_peek();
        let handles = self
            .previews
            .iter()
            .filter(|p| p.chrome.app_key == key)
            .map(|p| p.source.handle)
            .collect::<Vec<_>>();
        if handles.is_empty() {
            return Err("App no longer has managed windows".into());
        }
        let focus = requested
            .filter(|h| handles.contains(h))
            .or_else(|| {
                self.app_focus
                    .get(key)
                    .copied()
                    .filter(|h| handles.contains(h))
            })
            .unwrap_or(handles[0]);
        // A paused enrollment watcher can leave a tracked member minimized by
        // Windows. Reconcile physical visibility before restore-all decisions.
        for p in self
            .previews
            .iter_mut()
            .filter(|p| p.chrome.app_key == key && p.parking.is_none())
        {
            let h = platform::hwnd(p.source.handle);
            let mut r = RECT::default();
            p.presented = IsWindowVisible(h) != 0
                && IsIconic(h) == 0
                && GetWindowRect(h, &mut r) != 0
                && !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null();
        }
        if let Some(w) = &self.overview {
            if w.visible() {
                w.hide();
            }
        }
        self.capture_app_layouts()?;
        self.leave_custom(None)?;
        for handle in &handles {
            self.restore_app_window(*handle)?;
        }
        self.activate_stage(&handles, Some(focus), None)?;
        self.active_app = Some(key.into());
        self.foreground_history.used(key);
        self.app_focus.insert(key.into(), focus);
        if let Some(i) = self.previews.iter().position(|p| p.source.handle == focus) {
            self.selected = i;
        }
        Ok(())
    }
    pub(super) unsafe fn open_only(&mut self, handle: u64) -> Result<(), String> {
        self.open_window_gesture(handle, None)
    }
    pub(super) unsafe fn show_one(&mut self, handle: u64) -> Result<(), String> {
        self.require_allowed(handle)?;
        self.cancel_peek();
        self.session.managed(handle)?;
        let index = self
            .previews
            .iter()
            .position(|p| p.source.handle == handle)
            .ok_or("Window no longer exists")?;
        self.previews[index].parking = None;
        let key = self.previews[index].chrome.app_key.clone();
        let mut shown = self
            .previews
            .iter()
            .filter(|p| p.presented)
            .map(|p| p.source.handle)
            .collect::<Vec<_>>();
        let session = &mut self.session;
        let previews = &mut self.previews;
        let result =
            crate::sidebar::open_individual(&mut shown, &mut self.active, handle, |action, h| {
                let p = previews
                    .iter_mut()
                    .find(|p| p.source.handle == h)
                    .ok_or("Window no longer exists")?;
                match action {
                    crate::sidebar::Action::Show => {
                        session.show(h, p.latest_placement.as_ref())?;
                        p.state = "Shown".into();
                    }
                    crate::sidebar::Action::Focus => {
                        session.focus(h)?;
                        p.state = "Active".into();
                    }
                    crate::sidebar::Action::Park => {
                        return Err("Single-window opening cannot park other windows".into())
                    }
                }
                Ok(())
            });
        for p in &mut self.previews {
            p.presented = shown.contains(&p.source.handle);
        }
        if result.is_ok() {
            self.active_group = None;
            self.active_app = self
                .active_custom
                .map(crate::custom_groups::key)
                .or(Some(key.clone()));
            if self.previews[index].custom_scope.is_none() {
                self.app_focus.insert(key, handle);
            }
            self.selected = index;
            if let Some(key) = &self.active_app {
                self.foreground_history.used(key);
            }
        }
        result
    }
    pub(super) unsafe fn park_member(&mut self, handle: u64) -> Result<(), String> {
        self.require_allowed(handle)?;
        let original = self.session.managed(handle)?;
        let p = self
            .previews
            .iter_mut()
            .find(|p| p.source.handle == handle)
            .ok_or("Window no longer exists")?;
        if !p.presented {
            return Ok(());
        }
        let mut latest = platform::working_snapshot(
            platform::hwnd(handle),
            &original.property,
            p.latest_placement.as_ref(),
        )?;
        if latest.frame.is_none() {
            if let Some(o) = self
                .tracking
                .source()
                .and_then(|w| w.geometry(platform::hwnd(handle)))
            {
                o.apply_to(&mut latest);
            }
            if latest.frame.is_none() {
                latest.frame = p.latest_placement.as_ref().and_then(|w| w.frame);
            }
        }
        crate::model::before_minimize(&mut latest);
        p.latest_placement = Some(latest);
        p.parking = None;
        let target = self
            .session
            .park_with_layout(platform::hwnd(handle), p.latest_placement.as_ref())?;
        p.presented = false;
        p.state = "Parking".into();
        self.queue_parking_check(handle, target);
        if self.active == Some(handle) {
            self.active = None;
        }
        Ok(())
    }
    unsafe fn overview_anchor(&self, key: &str) -> Option<Rect> {
        let tile = self.tiles.iter().find(|t| t.key == key)?;
        let v = self.viewport();
        let top = tile.area[1].max(v[1]);
        let bottom = tile.area[3].min(v[3]);
        if bottom <= top {
            return None;
        }
        let mut origin = POINT { x: 0, y: 0 };
        ClientToScreen(self.window, &mut origin);
        let mut panel = RECT::default();
        GetWindowRect(self.window, &mut panel);
        Some([panel.left, origin.y + top, panel.right, origin.y + bottom])
    }
    pub(super) unsafe fn open_overview(&mut self, key: String) -> Result<(), String> {
        self.cancel_peek();
        self.set_sidebar_hover(None);
        if crate::custom_groups::id(&key).is_some() {
            self.refresh_windows();
        }
        let name = if let Some(id) = crate::custom_groups::id(&key) {
            self.custom_groups.group(id)?.name.clone()
        } else {
            self.previews
                .iter()
                .find(|p| p.chrome.app_key == key)
                .map(|p| p.chrome.app_name.clone())
                .ok_or("App no longer exists")?
        };
        let members = self.app_members(&key);
        let monitors = self.app_monitors();
        let anchor = self
            .overview_anchor(&key)
            .ok_or("Scroll the app tile into view before opening its overview")?;
        if self.overview.is_none() {
            self.overview = Some(crate::spatial::Window::new(self.window)?);
            self.overview
                .as_ref()
                .unwrap()
                .set_list_visible(self.overview_list_visible);
        }
        self.overview
            .as_ref()
            .unwrap()
            .set_size_percent(self.preview_sizes.flyout_percent);
        self.overview
            .as_ref()
            .unwrap()
            .show(key, name, members, monitors, self.backend, anchor)
    }
    pub(super) unsafe fn sync_overview(&self) {
        if let Some(w) = &self.overview {
            if w.visible() {
                w.set_size_percent(self.preview_sizes.flyout_percent);
                let key = w.key();
                let members = self.app_members(&key);
                if let Some(anchor) = self.overview_anchor(&key) {
                    w.update(members, self.app_monitors(), self.backend, anchor);
                } else {
                    w.hide();
                }
            }
        }
    }
    pub(super) unsafe fn tile_context(&mut self, source: HWND, l: LPARAM) {
        let key = self
            .app_controls
            .iter()
            .find(|(_, b)| b.handle == source)
            .map(|(key, _)| key.clone())
            .or_else(|| {
                if l == -1 {
                    self.previews
                        .get(self.selected)
                        .map(|p| p.chrome.app_key.clone())
                } else {
                    let mut p = POINT {
                        x: (l as u16) as i16 as i32,
                        y: ((l >> 16) as u16) as i16 as i32,
                    };
                    ScreenToClient(self.window, &mut p);
                    self.tile_at(p.x, p.y)
                }
            });
        if let Some(key) = key {
            let visible = self
                .overview
                .as_ref()
                .filter(|window| window.visible())
                .map(|window| window.key());
            if self.overview_context.closes(&key, visible.as_deref()) {
                if let Some(window) = &self.overview {
                    window.hide();
                }
                return;
            }
            if let Err(e) = self.open_overview(key) {
                self.show_error(e);
            }
        }
    }
}
