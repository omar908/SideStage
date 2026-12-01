//! Shared enrollment exclusions. Add a rule here instead of special cases in event handlers.
//! Both selectors, when supplied, must match. Never match localized window titles.
pub struct Rule {
    pub executable: Option<&'static str>,
    pub class: Option<&'static str>,
    pub reason: &'static str,
}
pub const RULES: &[Rule] = &[
    Rule {
        executable: Some("SearchHost.exe"),
        class: None,
        reason: "Windows Search interface",
    },
    Rule {
        executable: Some("SearchUI.exe"),
        class: None,
        reason: "Windows Search interface",
    },
    Rule {
        executable: Some("StartMenuExperienceHost.exe"),
        class: None,
        reason: "Windows Start menu",
    },
    Rule {
        executable: Some("ShellExperienceHost.exe"),
        class: None,
        reason: "Windows shell interface",
    },
    Rule {
        executable: Some("LockApp.exe"),
        class: None,
        reason: "Windows lock screen",
    },
    Rule {
        executable: None,
        class: Some("Shell_TrayWnd"),
        reason: "Windows taskbar",
    },
    Rule {
        executable: None,
        class: Some("Shell_SecondaryTrayWnd"),
        reason: "Windows taskbar",
    },
    Rule {
        executable: None,
        class: Some("Progman"),
        reason: "Windows desktop",
    },
    Rule {
        executable: None,
        class: Some("WorkerW"),
        reason: "Windows desktop",
    },
];
impl Rule {
    pub fn matches(&self, image: Option<&str>, class: &str) -> bool {
        (self.executable.is_some() || self.class.is_some())
            && self.executable.is_none_or(|expected| {
                image.is_some_and(|p| {
                    p.rsplit(['\\', '/'])
                        .next()
                        .is_some_and(|name| name.eq_ignore_ascii_case(expected))
                })
            })
            && self
                .class
                .is_none_or(|expected| class.eq_ignore_ascii_case(expected))
    }
}
pub fn reason(image: Option<&str>, class: &str) -> Option<&'static str> {
    RULES
        .iter()
        .find(|rule| rule.matches(image, class))
        .map(|rule| rule.reason)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_and_start_interfaces_are_excluded_by_exact_names() {
        for exe in [
            "SearchHost.exe",
            "SearchUI.exe",
            "StartMenuExperienceHost.exe",
        ] {
            assert!(reason(Some(exe), "AnyClass").is_some());
            assert!(reason(
                Some(&format!(
                    r"C:\Windows\SystemApps\Package\{}",
                    exe.to_uppercase()
                )),
                "AnyClass"
            )
            .is_some());
            for near in [format!("Other{exe}"), format!("{exe}.bak")] {
                assert_eq!(reason(Some(&near), "AnyClass"), None);
            }
        }
        for exe in [
            "explorer.exe",
            "ApplicationFrameHost.exe",
            "MySearchHost.exe",
        ] {
            assert_eq!(reason(Some(exe), "NormalWindow"), None);
        }
    }
    #[test]
    fn lock_app_is_excluded_by_exact_executable_identity_in_any_path_or_case() {
        for image in [
            "LockApp.exe",
            r"C:\Windows\SystemApps\Microsoft.LockApp_cw5n1h2txyewy\LOCKAPP.EXE",
            "C:/Windows/SystemApps/LockApp.exe",
        ] {
            assert_eq!(reason(Some(image), "AnyClass"), Some("Windows lock screen"));
        }
        for image in [
            "NotLockApp.exe",
            "LockApp.exe.backup",
            "LockAppHelper.exe",
            "notepad.exe",
        ] {
            assert_eq!(reason(Some(image), "NormalWindow"), None);
        }
    }
    #[test]
    fn shell_experience_host_is_excluded_without_excluding_explorer_or_other_hosts() {
        for image in [
            "ShellExperienceHost.exe",
            r"C:\Windows\SystemApps\ShellExperienceHost_cw5n1h2txyewy\SHELLEXPERIENCEHOST.EXE",
        ] {
            assert_eq!(
                reason(Some(image), "Windows.UI.Core.CoreWindow"),
                Some("Windows shell interface")
            );
        }
        for image in [
            "explorer.exe",
            "ApplicationFrameHost.exe",
            "ShellExperienceHostHelper.exe",
            "ShellExperienceHost.exe.bak",
        ] {
            assert_eq!(reason(Some(image), "Windows.UI.Core.CoreWindow"), None);
        }
    }
    #[test]
    fn shell_rules_still_apply_when_process_identity_is_unavailable() {
        for class in [
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "Progman",
            "WorkerW",
        ] {
            assert!(reason(None, class).is_some());
        }
        assert_eq!(reason(None, "NormalWindow"), None);
    }
    #[test]
    fn future_rules_can_narrow_by_both_selectors_without_matching_everything() {
        let rule = Rule {
            executable: Some("example.exe"),
            class: Some("Utility"),
            reason: "test",
        };
        assert!(rule.matches(Some(r"C:\Apps\Example.exe"), "Utility"));
        assert!(!rule.matches(Some("other.exe"), "Utility"));
        assert!(!rule.matches(Some("example.exe"), "Document"));
        assert!(!rule.matches(None, "Utility"));
        assert!(!Rule {
            executable: None,
            class: None,
            reason: "invalid"
        }
        .matches(Some("anything.exe"), "Anything"));
        assert!(RULES
            .iter()
            .all(|r| r.executable.is_some() || r.class.is_some()));
    }
}
