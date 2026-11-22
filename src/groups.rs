//! Session-only organization. App buckets never imply shared window behavior.
use std::collections::{HashMap, HashSet};
pub type Id = u64;
#[derive(Clone)]
pub struct Group {
    pub id: Id,
    pub name: String,
    pub collapsed: bool,
    pub last_focus: Option<u64>,
}
#[derive(Default)]
pub struct Book {
    pub groups: Vec<Group>,
    membership: HashMap<u64, Id>,
    pub collapsed_apps: HashSet<String>,
    next: Id,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Flat,
    Applications,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    #[default]
    Preview,
    Compact,
    Titles,
}
impl Density {
    pub fn height(self) -> i32 {
        match self {
            Self::Preview => 220,
            Self::Compact => 132,
            Self::Titles => 76,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Preview => "Preview cards",
            Self::Compact => "Compact previews",
            Self::Titles => "Titles only",
        }
    }
    pub fn has_preview(self) -> bool {
        self != Self::Titles
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Group(Id),
    Application(String),
    Window(u64),
}
pub struct Row {
    pub kind: Kind,
    pub top: i32,
    pub height: i32,
}
pub struct Window {
    pub handle: u64,
    pub app_key: String,
    pub app_name: String,
}
impl Book {
    fn checked_name(&self, name: &str, except: Option<Id>) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
            return Err("Use a group name between 1 and 64 characters".into());
        }
        if self
            .groups
            .iter()
            .any(|g| Some(g.id) != except && g.name.to_lowercase() == name.to_lowercase())
        {
            return Err("A group with that name already exists".into());
        }
        Ok(name.into())
    }
    pub fn create(&mut self, name: &str) -> Result<Id, String> {
        let name = self.checked_name(name, None)?;
        if self.groups.len() >= 64 {
            return Err("This prototype supports 64 custom groups".into());
        }
        self.next += 1;
        let id = self.next;
        self.groups.push(Group {
            id,
            name,
            collapsed: false,
            last_focus: None,
        });
        Ok(id)
    }
    pub fn rename(&mut self, id: Id, name: &str) -> Result<(), String> {
        let name = self.checked_name(name, Some(id))?;
        self.group_mut(id)?.name = name;
        Ok(())
    }
    pub fn group(&self, id: Id) -> Result<&Group, String> {
        self.groups
            .iter()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists".into())
    }
    pub fn group_mut(&mut self, id: Id) -> Result<&mut Group, String> {
        self.groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("Group no longer exists".into())
    }
    pub fn of(&self, window: u64) -> Option<Id> {
        self.membership.get(&window).copied()
    }
    pub fn assign(&mut self, window: u64, id: Id) -> Result<(), String> {
        self.group(id)?;
        self.membership.insert(window, id);
        Ok(())
    }
    pub fn unassign(&mut self, window: u64) {
        self.membership.remove(&window);
    }
    pub fn dissolve(&mut self, id: Id) {
        self.groups.retain(|g| g.id != id);
        self.membership.retain(|_, g| *g != id);
    }
    pub fn clear(&mut self) {
        self.groups.clear();
        self.membership.clear();
        self.collapsed_apps.clear();
    }
    pub fn prune(&mut self, live: &HashSet<u64>) {
        self.membership.retain(|w, _| live.contains(w));
        for g in &mut self.groups {
            if g.last_focus.is_some_and(|w| !live.contains(&w)) {
                g.last_focus = None;
            }
        }
    }
    pub fn rows(&self, windows: &[Window], view: View, density: Density) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut top = 0;
        let mut push = |kind, height| {
            rows.push(Row { kind, top, height });
            top += height;
        };
        for g in &self.groups {
            push(Kind::Group(g.id), 84);
            if !g.collapsed {
                for w in windows.iter().filter(|w| self.of(w.handle) == Some(g.id)) {
                    push(Kind::Window(w.handle), density.height());
                }
            }
        }
        match view {
            View::Flat => {
                for w in windows.iter().filter(|w| self.of(w.handle).is_none()) {
                    push(Kind::Window(w.handle), density.height());
                }
            }
            View::Applications => {
                let mut apps: Vec<_> = windows
                    .iter()
                    .filter(|w| self.of(w.handle).is_none())
                    .map(|w| (w.app_key.clone(), w.app_name.clone()))
                    .collect();
                apps.sort_by_key(|(_, name)| name.to_lowercase());
                let mut seen = HashSet::new();
                apps.retain(|(key, _)| seen.insert(key.clone()));
                for (key, _) in apps {
                    push(Kind::Application(key.clone()), 46);
                    if !self.collapsed_apps.contains(&key) {
                        for w in windows
                            .iter()
                            .filter(|w| self.of(w.handle).is_none() && w.app_key == key)
                        {
                            push(Kind::Window(w.handle), density.height());
                        }
                    }
                }
            }
        }
        rows
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_buckets_do_not_create_membership_and_custom_assignment_is_exclusive() {
        let mut b = Book::default();
        let windows = vec![
            Window {
                handle: 1,
                app_key: "app".into(),
                app_name: "App".into(),
            },
            Window {
                handle: 2,
                app_key: "app".into(),
                app_name: "App".into(),
            },
        ];
        assert_eq!(
            b.rows(&windows, View::Applications, Density::Preview).len(),
            3
        );
        assert_eq!(b.of(1), None);
        let a = b.create("Work").unwrap();
        let c = b.create("Other").unwrap();
        assert!(b.create(" work ").is_err());
        b.assign(1, a).unwrap();
        b.assign(1, c).unwrap();
        assert_eq!(b.of(1), Some(c));
        assert_eq!(b.of(2), None);
        b.group_mut(c).unwrap().collapsed = true;
        let rows = b.rows(&windows, View::Applications, Density::Preview);
        assert!(!rows.iter().any(|r| r.kind == Kind::Window(1)));
        assert!(rows.iter().any(|r| r.kind == Kind::Window(2)));
        b.dissolve(c);
        assert_eq!(b.of(1), None);
        assert!(b
            .rows(&windows, View::Flat, Density::Preview)
            .iter()
            .any(|r| r.kind == Kind::Window(1)));
    }
    #[test]
    fn closed_sources_are_pruned_without_deleting_named_groups() {
        let mut b = Book::default();
        let id = b.create("Work").unwrap();
        b.assign(1, id).unwrap();
        b.group_mut(id).unwrap().last_focus = Some(1);
        b.prune(&HashSet::new());
        assert_eq!(b.of(1), None);
        assert!(b.group(id).unwrap().last_focus.is_none());
    }
}

#[cfg(test)]
mod density_tests {
    use super::*;
    #[test]
    fn all_densities_preserve_membership_and_contiguous_scroll_geometry() {
        let mut b = Book::default();
        let id = b.create("Work").unwrap();
        b.assign(1, id).unwrap();
        let windows = (1..=3)
            .map(|h| Window {
                handle: h,
                app_key: "app".into(),
                app_name: "App".into(),
            })
            .collect::<Vec<_>>();
        for density in [Density::Preview, Density::Compact, Density::Titles] {
            let rows = b.rows(&windows, View::Applications, density);
            let handles = rows
                .iter()
                .filter_map(|r| {
                    if let Kind::Window(h) = r.kind {
                        Some(h)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(handles, vec![1, 2, 3]);
            assert_eq!(b.of(1), Some(id));
            assert_eq!(b.of(2), None);
            let mut top = 0;
            for r in rows {
                assert_eq!(r.top, top);
                if matches!(r.kind, Kind::Window(_)) {
                    assert_eq!(r.height, density.height());
                }
                top += r.height;
            }
            assert_eq!(top, 84 + 46 + 3 * density.height());
        }
        assert!(!Density::Titles.has_preview());
        assert!(Density::Compact.has_preview());
    }
}
