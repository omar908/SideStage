//! Pure app/window selector state. Native UI is presentation only.
use crate::custom_groups::AppMember;
#[derive(Clone, Debug)]
pub struct WindowChoice {
    pub handle: u64,
    pub title: String,
    pub selected: bool,
}
#[derive(Clone, Debug)]
pub struct AppChoice {
    pub app: AppMember,
    pub all: bool,
    pub windows: Vec<WindowChoice>,
}
#[derive(Clone, Debug)]
pub struct Answer {
    pub name: String,
    pub apps: Vec<AppMember>,
    pub windows: Vec<u64>,
}
impl AppChoice {
    pub fn set_all(&mut self, all: bool) {
        if self.all && !all {
            for w in &mut self.windows {
                w.selected = true;
            }
        }
        self.all = all;
    }
    pub fn label(&self) -> String {
        format!(
            "{} — {}",
            self.app.name,
            if self.all {
                "All windows"
            } else {
                "Specific windows"
            }
        )
    }
}
pub fn answer(name: &str, choices: &[AppChoice], allow_empty: bool) -> Result<Answer, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err("Use a group name between 1 and 64 characters".into());
    }
    let mut apps = Vec::new();
    let mut windows = Vec::new();
    for app in choices {
        if app.all {
            if !crate::app_identity::valid(&app.app.app_key) {
                return Err(
                    "This app has no stable executable identity. Choose specific windows instead."
                        .into(),
                );
            }
            if app.app.name.trim().is_empty()
                || app.app.name.chars().count() > 128
                || app.app.name.chars().any(char::is_control)
            {
                return Err("Invalid app display name".into());
            }
            apps.push(app.app.clone());
        } else {
            windows.extend(app.windows.iter().filter(|w| w.selected).map(|w| w.handle));
        }
    }
    windows.sort_unstable();
    windows.dedup();
    if !allow_empty && apps.is_empty() && windows.is_empty() {
        return Err("Select at least one app or window".into());
    }
    Ok(Answer {
        name: name.into(),
        apps,
        windows,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn choice() -> AppChoice {
        AppChoice {
            app: AppMember {
                name: "Editor".into(),
                app_key: r"C:\Apps\Editor.exe".into(),
            },
            all: false,
            windows: vec![WindowChoice {
                handle: 10,
                title: "Document".into(),
                selected: true,
            }],
        }
    }
    #[test]
    fn all_and_specific_are_exclusive_and_switching_freezes_current_windows() {
        let mut app = choice();
        app.set_all(true);
        let a = answer("Work", &[app.clone()], false).unwrap();
        assert_eq!(a.apps.len(), 1);
        assert!(a.windows.is_empty());
        app.set_all(false);
        let a = answer("Work", &[app], false).unwrap();
        assert!(a.apps.is_empty());
        assert_eq!(a.windows, vec![10]);
    }
    #[test]
    fn mixed_groups_and_nonrunning_app_members_do_not_require_window_handles() {
        let mut app = choice();
        app.all = true;
        app.windows.clear();
        let a = answer("Work", &[app, choice()], false).unwrap();
        assert_eq!(a.apps.len(), 1);
        assert_eq!(a.windows, vec![10]);
        assert!(answer("Work", &[], false).is_err());
        assert!(answer("Work", &[], true).is_ok());
    }
}
