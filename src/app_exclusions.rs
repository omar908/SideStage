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
    crate::app_identity::key(path)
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
            if e.name.trim().is_empty()
                || e.name.chars().count() > 128
                || e.name.chars().any(char::is_control)
                || e.path.len() > 32768
                || e.path.chars().any(char::is_control)
                || !path.ends_with(".exe")
                || !crate::app_identity::valid(&e.path)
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

#[cfg(test)]
mod deployment_tests {
    #[test]
    fn persisted_installed_app_exclusion_does_not_silently_exclude_a_development_copy() {
        let saved = r#"[{"name":"clippy","path":"C:\\Users\\Test\\AppData\\Local\\clippy-board\\clippy.exe"}]"#;
        let mut book: super::Book = serde_json::from_str(saved).unwrap();
        assert!(book.contains(r"c:\users\test\appdata\local\clippy-board\clippy.exe"));
        let development = r"D:\Code\clippy\src-tauri\target\release\clippy.exe";
        assert!(!book.contains(development));
        book.add(super::Entry {
            name: "clippy development".into(),
            path: development.into(),
        })
        .unwrap();
        assert!(book.contains(development));
        book.allow(&[development.into()]);
        assert!(!book.contains(development));
        assert!(book.contains(r"C:\Users\Test\AppData\Local\clippy-board\clippy.exe"));
    }
}

#[cfg(test)]
mod package_tests {
    use super::*;
    const OLD: &str = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1201.5006.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe";
    const NEW: &str = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1209.2770.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe";
    #[test]
    fn excluding_old_package_blocks_updated_version_and_allowing_new_removes_old_rule() {
        let mut book = Book::default();
        book.add(Entry {
            name: "ChatGPT".into(),
            path: OLD.into(),
        })
        .unwrap();
        assert!(book.contains(NEW));
        assert!(!book.contains(&NEW.replace("ChatGPT.exe", "Helper.exe")));
        book.add(Entry {
            name: "Updated".into(),
            path: NEW.into(),
        })
        .unwrap();
        assert_eq!(book.0.len(), 1);
        book.allow(&[crate::app_identity::key(NEW)]);
        assert!(!book.contains(OLD));
        assert!(!book.contains(NEW));
    }
}
