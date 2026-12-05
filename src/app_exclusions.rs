//! User rules are separate from built-in system exclusions and never match titles.
use serde::{Deserialize, Serialize};
pub const BLOCKED: &str =
    "This app is excluded. Allow it again in Settings → Advanced → Excluded apps.";
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Book(pub Vec<Entry>);
fn identity(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}
impl Entry {
    pub fn matches(&self, path: &str) -> bool {
        identity(&self.path) == identity(path)
    }
}
impl Book {
    pub fn contains(&self, path: &str) -> bool {
        self.0.iter().any(|e| e.matches(path))
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.0.len() > 256 {
            return Err("Too many excluded apps (maximum 256)".into());
        }
        let mut seen = std::collections::HashSet::new();
        for e in &self.0 {
            let path = identity(&e.path);
            let drive = path.as_bytes().get(1) == Some(&b':')
                && path.as_bytes().get(2) == Some(&b'\\')
                && path.as_bytes()[0].is_ascii_alphabetic();
            if e.name.trim().is_empty()
                || e.name.chars().count() > 128
                || e.name.chars().any(char::is_control)
                || e.path.len() > 32768
                || e.path.chars().any(char::is_control)
                || !path.ends_with(".exe")
                || !(drive || path.starts_with("\\\\"))
                || !seen.insert(path)
            {
                return Err("Invalid or duplicate excluded app".into());
            }
        }
        Ok(())
    }
    pub fn add(&mut self, entry: Entry) -> Result<(), String> {
        let mut next = self.clone();
        if !next.contains(&entry.path) {
            next.0.push(entry);
        }
        next.validate()?;
        next.0
            .sort_by_key(|e| (e.name.to_lowercase(), identity(&e.path)));
        *self = next;
        Ok(())
    }
    pub fn allow(&mut self, paths: &[String]) {
        self.0
            .retain(|e| !paths.iter().any(|p| identity(p) == identity(&e.path)));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_executable_identity_ignores_case_and_separator_but_not_other_copies() {
        let mut b = Book::default();
        b.add(Entry {
            name: "Editor".into(),
            path: r"C:\Apps\Editor.exe".into(),
        })
        .unwrap();
        assert!(b.contains("c:/apps/EDITOR.EXE"));
        for path in [
            r"D:\Apps\Editor.exe",
            r"C:\Apps\EditorHelper.exe",
            r"C:\Apps\Editor.exe.bak",
            "Editor",
        ] {
            assert!(!b.contains(path));
        }
        b.add(Entry {
            name: "Same".into(),
            path: r"c:\apps\editor.EXE".into(),
        })
        .unwrap();
        assert_eq!(b.0.len(), 1);
        let restored: Book = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(b, restored);
        b.allow(&["c:/apps/editor.exe".into()]);
        assert!(b.0.is_empty());
    }
    #[test]
    fn bad_rules_are_rejected_without_changing_existing_rules() {
        let mut b = Book::default();
        for path in [
            "pid:123",
            "Editor.exe",
            r"C:Editor.exe",
            r"C:\Apps\Editor.dll",
        ] {
            assert!(b
                .add(Entry {
                    name: "Editor".into(),
                    path: path.into()
                })
                .is_err());
            assert!(b.0.is_empty());
        }
        assert!(b
            .add(Entry {
                name: "\n".into(),
                path: r"C:\Apps\Editor.exe".into()
            })
            .is_err());
    }
}
