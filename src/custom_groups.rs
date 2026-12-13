//! Persistent workspace membership and independent layouts. No window actions here.
use crate::model::SavedWindow;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub title: String,
    pub marker: String,
    pub app_key: String,
    pub layout: SavedWindow,
}
impl Entry {
    pub fn matches(&self, current: &SavedWindow) -> bool {
        self.layout.hwnd == current.hwnd
            && self.layout.pid == current.pid
            && self.layout.process_created == current.process_created
    }
    pub fn placement(&self, current: &SavedWindow) -> Result<SavedWindow, String> {
        if !self.matches(current) {
            return Err("Saved group window is unavailable or changed identity".into());
        }
        let mut layout = self.layout.clone();
        layout.property = current.property.clone();
        Ok(layout)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppMember {
    pub name: String,
    pub app_key: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub apps: Vec<AppMember>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    #[default]
    Manual,
    RecentlyUsed,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub order: Order,
    pub groups: Vec<Group>,
    pub app_layouts: Vec<Entry>,
    recent: Vec<u64>,
    next: u64,
}
/// Keep a fully off-screen saved arrangement recoverable after monitor changes.
pub fn visible_placement(mut layout: SavedWindow, monitors: &[[i32; 4]]) -> SavedWindow {
    let Some(r) = crate::model::restoration_screen(&layout) else {
        return layout;
    };
    if monitors
        .iter()
        .any(|m| r[0] < m[2] && r[2] > m[0] && r[1] < m[3] && r[3] > m[1])
    {
        return layout;
    }
    if let Some(m) = monitors
        .iter()
        .min_by_key(|m| (r[0] as i64 - m[0] as i64).abs() + (r[1] as i64 - m[1] as i64).abs())
    {
        let width = (r[2] as i64 - r[0] as i64).clamp(1, (m[2] - m[0]).max(1) as i64) as i32;
        let height = (r[3] as i64 - r[1] as i64).clamp(1, (m[3] - m[1]).max(1) as i64) as i32;
        let corrected = [m[0], m[1], m[0] + width, m[1] + height];
        layout.frame = Some(corrected);
        layout.normal_screen = Some(corrected);
    }
    layout
}
pub fn key(id: u64) -> String {
    format!("custom-group:{id}")
}
pub fn id(key: &str) -> Option<u64> {
    key.strip_prefix("custom-group:")?.parse().ok()
}
impl Group {
    pub fn covers(&self, key: &str) -> bool {
        self.apps
            .iter()
            .any(|a| crate::app_identity::same(&a.app_key, key))
    }
    /// Current membership for foreground routing, with native lifetime markers supplied
    /// by the adapter. A recycled handle or closed exact slot cannot claim a window.
    pub fn contains_window(
        &self,
        app: &str,
        current: Option<&SavedWindow>,
        mut live: impl FnMut(&Entry) -> bool,
    ) -> bool {
        self.covers(app)
            || self.entries.iter().any(|entry| {
                crate::app_identity::same(&entry.app_key, app)
                    && current.is_some_and(|window| entry.matches(window))
                    && live(entry)
            })
    }
    pub fn remove_on_minimize(&self, key: &str) -> bool {
        !self.covers(key)
    }
}
impl Book {
    pub fn validate(&self) -> Result<(), String> {
        if self.app_layouts.len() > crate::model::MAX_MANAGED || self.recent.len() > 64 {
            return Err("Too many saved layouts".into());
        }
        let mut seen = std::collections::HashSet::new();
        if self.app_layouts.iter().any(|e| {
            !seen.insert(e.layout.hwnd) || !e.marker.starts_with("StageManagerPrototype.Workspace.")
        }) {
            return Err("Invalid app layout identity".into());
        }
        if self.groups.len() > 64 {
            return Err("Too many custom groups".into());
        }
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for g in &self.groups {
            if g.id == 0
                || g.id > self.next
                || !ids.insert(g.id)
                || !names.insert(g.name.to_lowercase())
                || g.name.trim().is_empty()
                || g.name.chars().count() > 64
                || g.name.chars().any(char::is_control)
                || g.entries.len() > crate::model::MAX_MANAGED
            {
                return Err("Invalid saved custom group".into());
            }
            if g.apps.len() > crate::model::MAX_MANAGED {
                return Err("Too many app members".into());
            }
            let mut app_keys = std::collections::HashSet::new();
            for app in &g.apps {
                if app.name.trim().is_empty()
                    || app.name.chars().count() > 128
                    || app.name.chars().any(char::is_control)
                    || !crate::app_identity::valid(&app.app_key)
                    || !app_keys.insert(crate::app_identity::key(&app.app_key))
                {
                    return Err("Invalid or duplicate app membership".into());
                }
            }
            let mut members = std::collections::HashSet::new();
            for e in &g.entries {
                if !e.marker.starts_with("StageManagerPrototype.Workspace.")
                    || !members.insert(e.layout.hwnd)
                    || !e.layout.property.starts_with("StageManagerPrototype.")
                    || e.layout.hwnd == 0
                {
                    return Err("Invalid saved group membership".into());
                }
            }
        }
        Ok(())
    }
    pub fn remember_app(&mut self, entry: Entry) {
        if let Some(existing) = self
            .app_layouts
            .iter_mut()
            .find(|e| e.layout.hwnd == entry.layout.hwnd)
        {
            *existing = entry;
        } else if self.app_layouts.len() < crate::model::MAX_MANAGED {
            self.app_layouts.push(entry);
        }
    }
    pub fn app_entry(&self, current: &SavedWindow) -> Option<&Entry> {
        self.app_layouts.iter().find(|e| e.matches(current))
    }
    pub fn used(&mut self, id: u64) {
        self.recent.retain(|g| *g != id);
        if self.groups.iter().any(|g| g.id == id) {
            self.recent.insert(0, id);
        }
    }
    pub fn ordered(&self, active: Option<u64>) -> Vec<&Group> {
        let mut groups = self.groups.iter().collect::<Vec<_>>();
        if self.order == Order::Manual {
            return groups;
        }
        groups.sort_by_key(|g| {
            (
                if active == Some(g.id) { 0 } else { 1 },
                self.recent
                    .iter()
                    .position(|id| *id == g.id)
                    .unwrap_or(usize::MAX),
            )
        });
        groups
    }
    /// The vector is the persistent manual order; MRU never mutates it.
    pub fn move_group(&mut self, id: u64, up: bool) -> Result<bool, String> {
        if self.order != Order::Manual {
            return Err("Switch Group order to Manual before moving groups".into());
        }
        let index = self
            .groups
            .iter()
            .position(|g| g.id == id)
            .ok_or("Group no longer exists")?;
        if (up && index == 0) || (!up && index + 1 == self.groups.len()) {
            return Ok(false);
        }
        let before = if up {
            Some(self.groups[index - 1].id)
        } else {
            self.groups.get(index + 2).map(|g| g.id)
        };
        self.move_before(id, before)
    }
    /// Shared insertion action for dragging; None appends after the final group.
    pub fn move_before(&mut self, id: u64, before: Option<u64>) -> Result<bool, String> {
        if self.order != Order::Manual {
            return Err("Group dragging requires Manual order".into());
        }
        let source = self
            .groups
            .iter()
            .position(|g| g.id == id)
            .ok_or("Group no longer exists")?;
        let destination = match before {
            Some(target) => self
                .groups
                .iter()
                .position(|g| g.id == target)
                .ok_or("Drop target no longer exists")?,
            None => self.groups.len(),
        };
        let destination = if destination > source {
            destination - 1
        } else {
            destination
        };
        if source == destination {
            return Ok(false);
        }
        let group = self.groups.remove(source);
        self.groups.insert(destination, group);
        Ok(true)
    }
    pub fn active_first(&self) -> bool {
        self.order == Order::RecentlyUsed
    }
    pub fn group(&self, id: u64) -> Result<&Group, String> {
        self.groups
            .iter()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists".into())
    }
    pub fn name(&self, name: &str, except: Option<u64>) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
            return Err("Use a group name between 1 and 64 characters".into());
        }
        if self
            .groups
            .iter()
            .any(|g| Some(g.id) != except && g.name.to_lowercase() == name.to_lowercase())
        {
            return Err("A group with this name already exists".into());
        }
        Ok(name.into())
    }
    pub fn create(&mut self, name: &str, entries: Vec<Entry>) -> Result<u64, String> {
        let name = self.name(name, None)?;
        if entries.is_empty() {
            return Err("Select at least one window".into());
        }
        if self.groups.len() >= 64 {
            return Err("Maximum of 64 custom groups reached".into());
        }
        self.next = self.next.checked_add(1).ok_or("Group ID limit reached")?;
        let id = self.next;
        self.groups.push(Group {
            id,
            name,
            entries,
            apps: Vec::new(),
        });
        if let Err(e) = self.validate() {
            self.groups.pop();
            return Err(e);
        }
        Ok(id)
    }
    pub fn create_mixed(
        &mut self,
        name: &str,
        entries: Vec<Entry>,
        apps: Vec<AppMember>,
    ) -> Result<u64, String> {
        if entries.is_empty() && apps.is_empty() {
            return Err("Select at least one app or window".into());
        }
        let mut next = self.clone();
        let name = next.name(name, None)?;
        if next.groups.len() >= 64 {
            return Err("Maximum of 64 custom groups reached".into());
        }
        next.next = next.next.checked_add(1).ok_or("Group ID limit reached")?;
        let id = next.next;
        next.groups.push(Group {
            id,
            name,
            entries,
            apps,
        });
        next.validate()?;
        *self = next;
        Ok(id)
    }
    pub fn set_mixed(
        &mut self,
        id: u64,
        entries: Vec<Entry>,
        apps: Vec<AppMember>,
    ) -> Result<(), String> {
        let mut next = self.clone();
        let g = next
            .groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists")?;
        g.entries = entries;
        g.apps = apps;
        next.validate()?;
        *self = next;
        Ok(())
    }
    /// Commit name and membership together; failed validation leaves the group untouched.
    pub fn edit_mixed(
        &mut self,
        id: u64,
        name: &str,
        entries: Vec<Entry>,
        apps: Vec<AppMember>,
    ) -> Result<(), String> {
        let mut next = self.clone();
        next.rename(id, name)?;
        next.set_mixed(id, entries, apps)?;
        *self = next;
        Ok(())
    }
    pub fn remove_app(&mut self, id: u64, key: &str) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            if !g.covers(key) {
                return;
            }
            g.apps
                .retain(|a| !crate::app_identity::same(&a.app_key, key));
            g.entries
                .retain(|e| !crate::app_identity::same(&e.app_key, key));
        }
    }
    /// A newly observed window starts with its current placement in every matching group.
    /// Existing lifetime-matched snapshots remain independent, including inactive groups.
    pub fn include_app_window(&mut self, entry: Entry) -> Result<(), String> {
        let mut next = self.clone();
        for g in &mut next.groups {
            if g.covers(&entry.app_key)
                && !g.entries.iter().any(|e| {
                    e.matches(&entry.layout)
                        && e.marker == entry.marker
                        && crate::app_identity::same(&e.app_key, &entry.app_key)
                })
            {
                if g.entries
                    .iter()
                    .any(|e| e.layout.hwnd == entry.layout.hwnd && !g.covers(&e.app_key))
                {
                    return Err("An exact saved window owns this slot. Remove or replace that closed slot before including the new app window.".into());
                }
                g.entries.retain(|e| e.layout.hwnd != entry.layout.hwnd);
                if g.entries.len() >= crate::model::MAX_MANAGED {
                    return Err("Group capacity reached".into());
                }
                g.entries.push(entry.clone());
            }
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn rename(&mut self, id: u64, name: &str) -> Result<(), String> {
        let name = self.name(name, Some(id))?;
        self.groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists")?
            .name = name;
        Ok(())
    }
    pub fn add(&mut self, id: u64, entry: Entry) -> Result<(), String> {
        if self
            .group(id)?
            .entries
            .iter()
            .any(|e| e.matches(&entry.layout) && e.marker == entry.marker)
        {
            return Ok(());
        }
        self.save_entry(id, entry)
    }
    pub fn save_entry(&mut self, id: u64, entry: Entry) -> Result<(), String> {
        let g = self
            .groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists")?;
        if let Some(e) = g
            .entries
            .iter_mut()
            .find(|e| e.layout.hwnd == entry.layout.hwnd)
        {
            *e = entry;
        } else {
            if g.entries.len() >= crate::model::MAX_MANAGED {
                return Err("Group capacity reached".into());
            }
            g.entries.push(entry);
        }
        Ok(())
    }
    pub fn autosave(&mut self, id: u64, updates: Vec<Entry>) -> Result<(), String> {
        let g = self
            .groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists")?;
        for update in updates {
            if let Some(entry) = g
                .entries
                .iter_mut()
                .find(|e| e.matches(&update.layout) && e.marker == update.marker)
            {
                *entry = update;
            }
        }
        Ok(())
    }
    pub fn set_members(&mut self, id: u64, entries: Vec<Entry>) -> Result<(), String> {
        let mut edited = self.clone();
        edited
            .groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists")?
            .entries = entries;
        edited.validate()?;
        *self = edited;
        Ok(())
    }
    /// Replace identity and metadata while keeping this slot's complete saved placement.
    pub fn replace(
        &mut self,
        id: u64,
        old: &Entry,
        mut replacement: Entry,
    ) -> Result<Entry, String> {
        let mut members = self.group(id)?.entries.clone();
        let index = members
            .iter()
            .position(|e| e == old)
            .ok_or("The placeholder changed; reopen Replace closed window")?;
        if members
            .iter()
            .enumerate()
            .any(|(i, e)| i != index && e.layout.hwnd == replacement.layout.hwnd)
        {
            return Err("That window already belongs to this group".into());
        }
        let identity = replacement.layout.clone();
        replacement.layout = old.layout.clone();
        replacement.layout.hwnd = identity.hwnd;
        replacement.layout.pid = identity.pid;
        replacement.layout.process_created = identity.process_created;
        replacement.layout.property = identity.property;
        members[index] = replacement.clone();
        self.set_members(id, members)?;
        Ok(replacement)
    }
    pub fn remove(&mut self, id: u64, handle: u64) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            let rules = g.apps.clone();
            g.entries.retain(|e| {
                e.layout.hwnd != handle
                    || rules
                        .iter()
                        .any(|a| crate::app_identity::same(&a.app_key, &e.app_key))
            });
        }
    }
    pub fn forget(&mut self, handle: u64) {
        self.app_layouts.retain(|e| e.layout.hwnd != handle);
        for g in &mut self.groups {
            g.entries.retain(|e| e.layout.hwnd != handle);
        }
    }
    pub fn delete(&mut self, id: u64) {
        self.recent.retain(|g| *g != id);
        self.groups.retain(|g| g.id != id);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_updates_match_app_rules_but_never_rebind_specific_window_slots() {
        let old = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1201.5006.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe";
        let new = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1209.2770.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe";
        let mut window = entry(30);
        window.app_key = crate::app_identity::key(old);
        let mut current = window.layout.clone();
        current.hwnd += 1;
        current.process_created += 1;
        let mut book = Book::default();
        let specific = book.create("Specific", vec![window.clone()]).unwrap();
        let all = book
            .create_mixed(
                "App",
                vec![],
                vec![AppMember {
                    name: "ChatGPT".into(),
                    app_key: old.into(),
                }],
            )
            .unwrap();
        let app = book.group(all).unwrap();
        assert!(app.covers(new));
        assert!(app.contains_window(new, Some(&current), |_| false));
        assert!(!app.remove_on_minimize(new));
        let exact = book.group(specific).unwrap();
        assert!(!exact.contains_window(new, Some(&current), |_| true));
        assert!(!exact.contains_window(new, Some(&window.layout), |_| false));
        assert!(exact.contains_window(new, Some(&window.layout), |_| true));
        assert!(exact.remove_on_minimize(new));
        assert!(window.placement(&current).is_err());
    }
    fn entry(x: i32) -> Entry {
        Entry {
            title: "Window".into(),
            marker: "StageManagerPrototype.Workspace.fixture".into(),
            app_key: "app".into(),
            layout: SavedWindow {
                hwnd: 1,
                pid: 2,
                process_created: 3,
                property: "StageManagerPrototype.fixture".into(),
                flags: 0,
                show: 1,
                min: [0; 2],
                max: [0; 2],
                normal: [x, 0, x + 800, 600],
                normal_screen: Some([x, 0, x + 800, 600]),
                frame: Some([x, 0, x + 800, 600]),
                region: None,
            },
        }
    }
    fn rule() -> AppMember {
        AppMember {
            name: "Editor".into(),
            app_key: r"C:\Apps\Editor.exe".into(),
        }
    }
    fn app_entry_at(x: i32) -> Entry {
        let mut e = entry(x);
        e.app_key = rule().app_key;
        e
    }
    #[test]
    fn foreground_membership_distinguishes_exact_lifetimes_and_all_window_rules() {
        let saved = entry(30);
        let mut group = Group {
            id: 1,
            name: "Work".into(),
            entries: vec![saved.clone()],
            apps: vec![],
        };
        assert!(group.contains_window("app", Some(&saved.layout), |_| true));
        assert!(!group.contains_window("app", Some(&saved.layout), |_| false));
        let mut reopened = saved.layout.clone();
        reopened.process_created += 1;
        assert!(!group.contains_window("app", Some(&reopened), |_| true));
        reopened = saved.layout.clone();
        reopened.hwnd += 1;
        assert!(!group.contains_window("app", Some(&reopened), |_| true));
        assert!(!group.contains_window("another-app", Some(&saved.layout), |_| true));
        group.apps.push(AppMember {
            name: "App".into(),
            app_key: "app".into(),
        });
        assert!(group.contains_window("app", Some(&reopened), |_| false));
        group.entries.clear();
        assert!(group.contains_window("app", Some(&reopened), |_| false));
        group.apps.clear();
        assert!(!group.contains_window("app", Some(&saved.layout), |_| true));
        group.entries.push(saved.clone());
        assert!(group.contains_window("app", Some(&saved.layout), |_| true));
        assert!(!group.contains_window("app", Some(&reopened), |_| true));
    }
    #[test]
    fn stale_app_removal_and_recycled_handles_cannot_delete_specific_members() {
        let mut b = Book::default();
        let id = b
            .create_mixed("Mixed", vec![entry(10)], vec![rule()])
            .unwrap();
        let before = b.clone();
        assert!(b.include_app_window(app_entry_at(500)).is_err());
        assert_eq!(b, before);
        let cache = app_entry_at(10);
        b.set_mixed(id, vec![cache.clone()], vec![]).unwrap();
        b.remove_app(id, &rule().app_key);
        assert_eq!(b.group(id).unwrap().entries, vec![cache.clone()]);
        b.set_mixed(id, vec![cache.clone()], vec![rule()]).unwrap();
        b.remove(id, cache.layout.hwnd);
        assert_eq!(b.group(id).unwrap().entries, vec![cache]);
    }
    #[test]
    fn legacy_groups_default_to_exact_windows_and_mixed_rules_round_trip() {
        let mut b = Book::default();
        let id = b.create("Legacy", vec![entry(10)]).unwrap();
        let mut json = serde_json::to_value(&b).unwrap();
        json["groups"][0].as_object_mut().unwrap().remove("apps");
        let old: Book = serde_json::from_value(json).unwrap();
        assert!(old.group(id).unwrap().apps.is_empty());
        assert_eq!(old.group(id).unwrap().entries, b.group(id).unwrap().entries);
        let mixed = b
            .create_mixed("Mixed", vec![entry(20)], vec![rule()])
            .unwrap();
        let loaded: Book = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        loaded.validate().unwrap();
        assert!(loaded.group(mixed).unwrap().covers("c:/apps/EDITOR.EXE"));
    }
    #[test]
    fn new_app_windows_join_shared_groups_without_overwriting_independent_layouts() {
        let mut b = Book::default();
        let a = b
            .create_mixed("A", vec![app_entry_at(10)], vec![rule()])
            .unwrap();
        let other = b
            .create_mixed("B", vec![app_entry_at(700)], vec![rule()])
            .unwrap();
        b.include_app_window(app_entry_at(999)).unwrap();
        assert_eq!(b.group(a).unwrap().entries[0].layout.normal[0], 10);
        assert_eq!(b.group(other).unwrap().entries[0].layout.normal[0], 700);
        let mut fresh = app_entry_at(400);
        fresh.layout.hwnd = 2;
        fresh.marker.push_str(".fresh");
        b.include_app_window(fresh.clone()).unwrap();
        for id in [a, other] {
            assert!(b.group(id).unwrap().entries.contains(&fresh));
        }
        b.remove_app(a, &rule().app_key);
        assert!(!b.group(a).unwrap().covers(&rule().app_key));
        assert!(b.group(a).unwrap().entries.is_empty());
        assert_eq!(b.group(other).unwrap().entries.len(), 2);
    }
    #[test]
    fn minimize_keeps_app_rules_and_stopped_windows_do_not_delete_the_app_member() {
        let mut b = Book::default();
        let id = b
            .create_mixed("Apps", vec![app_entry_at(10)], vec![rule()])
            .unwrap();
        let g = b.group(id).unwrap();
        assert!(!g.remove_on_minimize(&rule().app_key));
        assert!(g.remove_on_minimize(r"C:\Other\Editor.exe"));
        b.forget(1);
        assert!(b.group(id).unwrap().entries.is_empty());
        assert_eq!(b.group(id).unwrap().apps, vec![rule()]);
    }
    #[test]
    fn conversion_freezes_windows_and_invalid_rules_leave_the_book_unchanged() {
        let mut b = Book::default();
        let id = b
            .create_mixed("Apps", vec![app_entry_at(10)], vec![rule()])
            .unwrap();
        b.set_mixed(id, b.group(id).unwrap().entries.clone(), vec![])
            .unwrap();
        b.include_app_window({
            let mut e = app_entry_at(500);
            e.layout.hwnd = 2;
            e
        })
        .unwrap();
        assert_eq!(b.group(id).unwrap().entries.len(), 1);
        let before = b.clone();
        assert!(b.set_mixed(id, vec![], vec![rule(), rule()]).is_err());
        assert_eq!(b, before);
        assert!(b
            .create_mixed(
                "Bad",
                vec![],
                vec![AppMember {
                    name: "Unknown".into(),
                    app_key: "pid:123".into()
                }]
            )
            .is_err());
        assert_eq!(b, before);
    }
    #[test]
    fn replacement_preserves_slot_layout_but_uses_new_identity_and_only_changes_one_group() {
        let mut b = Book::default();
        let mut old = entry(340);
        old.layout.show = 3;
        old.layout.flags = 4;
        old.layout.min = [4, 5];
        old.layout.max = [100, 200];
        let group = b.create("Work", vec![old.clone()]).unwrap();
        let other = b.create("Other", vec![old.clone()]).unwrap();
        let mut new = entry(20);
        new.layout.hwnd = 9;
        new.layout.pid = 90;
        new.layout.process_created = 900;
        new.layout.property = "StageManagerPrototype.new-session".into();
        new.marker = "StageManagerPrototype.Workspace.new".into();
        new.title = "Replacement".into();
        new.app_key = "another-app".into();
        b.remember_app(new.clone());
        let app_baseline = b.app_layouts.clone();
        let result = b.replace(group, &old, new.clone()).unwrap();
        let mut expected = new.clone();
        expected.layout = old.layout.clone();
        expected.layout.hwnd = new.layout.hwnd;
        expected.layout.pid = new.layout.pid;
        expected.layout.process_created = new.layout.process_created;
        expected.layout.property = new.layout.property.clone();
        assert_eq!(result, expected);
        assert_eq!(b.group(group).unwrap().entries, vec![expected.clone()]);
        assert_eq!(b.group(other).unwrap().entries, vec![old]);
        assert_eq!(b.app_layouts, app_baseline);
        assert!(expected.placement(&new.layout).is_ok());
        let restored: Book = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        assert_eq!(restored, b);
    }
    #[test]
    fn replacement_rejects_changed_slots_and_duplicate_members_atomically() {
        let mut b = Book::default();
        let old = entry(100);
        let mut another = entry(200);
        another.layout.hwnd = 2;
        let id = b
            .create("Work", vec![old.clone(), another.clone()])
            .unwrap();
        let before = b.clone();
        assert!(b.replace(id, &old, another).is_err());
        assert_eq!(b, before);
        let mut changed = old.clone();
        changed.marker.push_str("-changed");
        let mut new = entry(300);
        new.layout.hwnd = 3;
        assert!(b.replace(id, &changed, new).is_err());
        assert_eq!(b, before);
        // Windows can recycle a closed handle: its new lifetime is an explicit valid choice.
        let mut renewed = old.clone();
        renewed.layout.pid += 1;
        renewed.layout.process_created += 1;
        renewed.marker.push_str("-renewed");
        assert!(b.replace(id, &old, renewed).is_ok());
    }
    #[test]
    fn shared_windows_keep_independent_layouts_and_membership() {
        let mut b = Book::default();
        let a = b.create("Work", vec![entry(0)]).unwrap();
        let c = b.create("Research", vec![entry(300)]).unwrap();
        assert_eq!(b.group(a).unwrap().entries[0].layout.normal[0], 0);
        assert_eq!(b.group(c).unwrap().entries[0].layout.normal[0], 300);
        b.remove(a, 1);
        assert_eq!(b.group(c).unwrap().entries.len(), 1);
        b.delete(a);
        assert_eq!(b.groups.len(), 1);
        b.forget(1);
        assert!(b.group(c).unwrap().entries.is_empty());
    }
    #[test]
    fn restoration_refuses_recycled_identity_and_never_edits_original() {
        let e = entry(300);
        let original = entry(0).layout;
        assert_eq!(e.placement(&original).unwrap().normal[0], 300);
        assert_eq!(original.normal[0], 0);
        let mut renewed = original.clone();
        renewed.property = "StageManagerPrototype.new-session".into();
        assert_eq!(e.placement(&renewed).unwrap().property, renewed.property);
        for field in 0..3 {
            let mut wrong = original.clone();
            match field {
                0 => wrong.hwnd += 1,
                1 => wrong.pid += 1,
                _ => wrong.process_created += 1,
            };
            assert!(e.placement(&wrong).is_err());
        }
    }
    #[test]
    fn adding_existing_members_does_not_overwrite_the_saved_layout() {
        let mut b = Book::default();
        let a = b.create("Work", vec![entry(0)]).unwrap();
        let c = b.create("Other", vec![entry(300)]).unwrap();
        b.add(a, entry(600)).unwrap();
        assert_eq!(b.group(a).unwrap().entries[0].layout.normal[0], 0);
        b.save_entry(a, entry(600)).unwrap();
        assert_eq!(b.group(a).unwrap().entries[0].layout.normal[0], 600);
        assert_eq!(b.group(c).unwrap().entries[0].layout.normal[0], 300);
    }
    #[test]
    fn disconnected_monitor_layout_returns_to_a_visible_work_area() {
        let mut layout = entry(4000).layout;
        let corrected =
            visible_placement(layout.clone(), &[[-1920, 0, 0, 1080], [0, 0, 1920, 1080]]);
        assert_eq!(corrected.frame, Some([0, 0, 800, 600]));
        assert_eq!(layout.frame, Some([4000, 0, 4800, 600]));
        layout.frame = Some([-1800, 30, -1000, 630]);
        assert_eq!(
            visible_placement(layout.clone(), &[[-1920, 0, 0, 1080]]),
            layout
        );
    }
    #[test]
    fn autosave_updates_only_current_members_of_the_requested_group() {
        let mut b = Book::default();
        let a = b.create("Work", vec![entry(0)]).unwrap();
        let other = b.create("Research", vec![entry(300)]).unwrap();
        b.autosave(a, vec![entry(600)]).unwrap();
        assert_eq!(b.group(a).unwrap().entries[0].layout.normal[0], 600);
        assert_eq!(b.group(other).unwrap().entries[0].layout.normal[0], 300);
        let mut stale = entry(900);
        stale.marker.push_str(".other");
        b.autosave(a, vec![stale]).unwrap();
        assert_eq!(b.group(a).unwrap().entries[0].layout.normal[0], 600);
        b.remove(a, 1);
        b.autosave(a, vec![entry(900)]).unwrap();
        assert!(b.group(a).unwrap().entries.is_empty());
    }
    #[test]
    fn checklist_membership_edits_are_atomic_and_allow_empty_groups() {
        let mut b = Book::default();
        let a = b.create("Work", vec![entry(0)]).unwrap();
        let other = b.create("Research", vec![entry(300)]).unwrap();
        let before = b.clone();
        assert!(b.set_members(a, vec![entry(600), entry(600)]).is_err());
        assert_eq!(b, before);
        b.set_members(a, vec![]).unwrap();
        assert!(b.group(a).unwrap().entries.is_empty());
        assert_eq!(b.group(other).unwrap().entries[0].layout.normal[0], 300);
    }
    #[test]
    fn app_layouts_are_independent_from_custom_autosave_and_survive_roundtrip() {
        let mut b = Book::default();
        let a = b.create("Work", vec![entry(300)]).unwrap();
        let other = b.create("Research", vec![entry(600)]).unwrap();
        b.remember_app(entry(0));
        b.autosave(a, vec![entry(900)]).unwrap();
        b.used(a);
        assert_eq!(b.app_entry(&entry(900).layout).unwrap().layout.normal[0], 0);
        assert_eq!(b.group(other).unwrap().entries[0].layout.normal[0], 600);
        let loaded: Book = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        loaded.validate().unwrap();
        assert_eq!(b, loaded);
        b.remember_app(entry(50));
        assert_eq!(b.group(a).unwrap().entries[0].layout.normal[0], 900);
        assert_eq!(b.app_layouts[0].layout.normal[0], 50);
    }
    #[test]
    fn drag_insertions_and_menu_moves_share_ordering_without_editing_group_contents() {
        let mut b = Book::default();
        let a = b.create("A", vec![entry(0)]).unwrap();
        let c = b.create("B", vec![entry(300)]).unwrap();
        let d = b.create("C", vec![entry(600)]).unwrap();
        let originals = b.groups.clone();
        assert!(b.move_before(a, None).unwrap());
        assert_eq!(
            b.groups.iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![c, d, a]
        );
        assert!(b.move_before(a, Some(c)).unwrap());
        assert_eq!(
            b.groups.iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![a, c, d]
        );
        assert!(b.move_before(a, Some(d)).unwrap());
        assert_eq!(
            b.groups.iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![c, a, d]
        );
        let before = b.clone();
        assert!(!b.move_before(a, Some(a)).unwrap());
        assert!(!b.move_before(a, Some(d)).unwrap());
        assert!(b.move_before(a, Some(999)).is_err());
        assert!(b.move_before(999, None).is_err());
        assert_eq!(b, before);
        b.move_group(a, true).unwrap();
        assert_eq!(
            b.groups.iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![a, c, d]
        );
        for g in originals {
            assert_eq!(b.group(g.id).unwrap(), &g);
        }
        b.order = Order::RecentlyUsed;
        let recent = b.clone();
        assert!(b.move_before(a, None).is_err());
        assert_eq!(b, recent);
    }
    #[test]
    fn manual_is_default_and_activation_cannot_reorder_even_empty_groups() {
        let mut b = Book::default();
        let a = b.create("First", vec![entry(0)]).unwrap();
        let c = b.create("Second", vec![entry(300)]).unwrap();
        let d = b.create("Third", vec![entry(600)]).unwrap();
        b.remove(c, 1);
        for active in [d, c, a, d] {
            b.used(active);
            assert_eq!(
                b.ordered(Some(active))
                    .iter()
                    .map(|g| g.id)
                    .collect::<Vec<_>>(),
                vec![a, c, d]
            );
        }
        assert_eq!(b.order, Order::Manual);
        assert!(!b.active_first());
    }
    #[test]
    fn manual_moves_preserve_members_layouts_ids_and_reject_invalid_or_boundary_moves() {
        let mut b = Book::default();
        let a = b.create("First", vec![entry(0)]).unwrap();
        let c = b.create("Second", vec![entry(300)]).unwrap();
        let d = b.create("Third", vec![entry(600)]).unwrap();
        let original = b.groups.clone();
        assert!(!b.move_group(a, true).unwrap());
        assert!(!b.move_group(d, false).unwrap());
        assert!(b.move_group(999, true).is_err());
        assert_eq!(b.groups, original);
        assert!(b.move_group(c, true).unwrap());
        assert_eq!(
            b.ordered(Some(a)).iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![c, a, d]
        );
        assert!(b.move_group(a, false).unwrap());
        assert_eq!(
            b.ordered(Some(a)).iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![c, d, a]
        );
        for g in original {
            assert_eq!(b.group(g.id).unwrap(), &g);
        }
        let loaded: Book = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        assert_eq!(loaded, b);
    }
    #[test]
    fn switching_order_modes_keeps_independent_manual_order_and_live_recent_history() {
        let mut b = Book::default();
        let a = b.create("First", vec![entry(0)]).unwrap();
        let c = b.create("Second", vec![entry(300)]).unwrap();
        let d = b.create("Third", vec![entry(600)]).unwrap();
        b.move_group(c, true).unwrap();
        b.used(c);
        b.used(d);
        b.order = Order::RecentlyUsed;
        assert_eq!(
            b.ordered(Some(a)).iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![a, d, c]
        );
        let before = b.clone();
        assert!(b.move_group(a, true).is_err());
        assert_eq!(b, before);
        b.order = Order::Manual;
        assert_eq!(
            b.ordered(Some(d)).iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![c, a, d]
        );
        b.delete(a);
        let new = b.create("New", vec![entry(900)]).unwrap();
        assert_eq!(
            b.ordered(Some(d)).iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![c, d, new]
        );
    }
    #[test]
    fn legacy_group_preferences_load_in_manual_order_without_losing_recent_history() {
        let mut b = Book::default();
        let a = b.create("First", vec![entry(0)]).unwrap();
        let c = b.create("Second", vec![entry(300)]).unwrap();
        b.used(c);
        let mut value = serde_json::to_value(&b).unwrap();
        value.as_object_mut().unwrap().remove("order");
        let mut loaded: Book = serde_json::from_value(value).unwrap();
        loaded.validate().unwrap();
        assert_eq!(loaded.order, Order::Manual);
        assert_eq!(
            loaded
                .ordered(Some(c))
                .iter()
                .map(|g| g.id)
                .collect::<Vec<_>>(),
            vec![a, c]
        );
        loaded.order = Order::RecentlyUsed;
        assert_eq!(loaded.ordered(None)[0].id, c);
    }
    #[test]
    fn recent_groups_change_order_only_when_used_and_active_stays_first() {
        let mut b = Book {
            order: Order::RecentlyUsed,
            ..Default::default()
        };
        let a = b.create("Work", vec![entry(0)]).unwrap();
        let c = b.create("Research", vec![entry(300)]).unwrap();
        let d = b.create("Other", vec![entry(600)]).unwrap();
        b.used(c);
        b.used(d);
        assert_eq!(
            b.ordered(Some(a)).iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![a, d, c]
        );
        assert_eq!(
            b.ordered(None).iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![d, c, a]
        );
        b.remove(d, 1);
        assert_eq!(b.ordered(Some(d))[0].id, d);
        b.delete(d);
        assert_eq!(b.ordered(None)[0].id, c);
    }
    #[test]
    fn minimizing_member_removes_only_that_groups_membership() {
        let mut b = Book::default();
        let a = b.create("Work", vec![entry(0)]).unwrap();
        let c = b.create("Research", vec![entry(300)]).unwrap();
        b.remember_app(entry(50));
        b.remove(a, 1);
        assert!(b.group(a).unwrap().entries.is_empty());
        assert_eq!(b.group(c).unwrap().entries.len(), 1);
        assert_eq!(b.app_layouts[0].layout.normal[0], 50);
    }
    #[test]
    fn groups_roundtrip_and_keep_unavailable_entries() {
        let mut b = Book::default();
        b.create("Work", vec![entry(0)]).unwrap();
        let loaded: Book = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(b, loaded);
        loaded.validate().unwrap();
        assert!(b.create(" work ", vec![entry(0)]).is_err());
        assert!(b.create("Empty", vec![]).is_err());
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    #[test]
    fn editing_name_and_membership_is_atomic_and_survives_serialization() {
        let rule = AppMember {
            name: "Editor".into(),
            app_key: r"C:\Apps\editor.exe".into(),
        };
        let mut book = Book::default();
        let id = book
            .create_mixed("Work", vec![], vec![rule.clone()])
            .unwrap();
        let other = book
            .create_mixed("Other", vec![], vec![rule.clone()])
            .unwrap();
        let before = book.clone();
        assert!(book.edit_mixed(id, "Other", vec![], vec![]).is_err());
        assert_eq!(book, before);
        assert!(book
            .edit_mixed(id, "New name", vec![], vec![rule.clone(), rule])
            .is_err());
        assert_eq!(book, before);
        book.edit_mixed(id, " New name ", vec![], vec![]).unwrap();
        assert_eq!(book.group(id).unwrap().name, "New name");
        assert!(book.group(id).unwrap().apps.is_empty());
        assert_eq!(book.group(other).unwrap(), before.group(other).unwrap());
        let restored: Book = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
        assert_eq!(restored, book);
        book.rename(id, "Name only").unwrap();
        assert_eq!(book.group(id).unwrap().name, "Name only");
    }
}
