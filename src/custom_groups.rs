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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub entries: Vec<Entry>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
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
        self.groups.push(Group { id, name, entries });
        if let Err(e) = self.validate() {
            self.groups.pop();
            return Err(e);
        }
        Ok(id)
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
    pub fn remove(&mut self, id: u64, handle: u64) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.entries.retain(|e| e.layout.hwnd != handle);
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
            },
        }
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
    fn recent_groups_change_order_only_when_used_and_active_stays_first() {
        let mut b = Book::default();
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
