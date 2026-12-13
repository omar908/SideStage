//! Versioned UI preferences, independent of recovery and executable locations.
mod backups;
use crate::{
    panel_geometry::{Options, Target},
    sidebar_layout::Mode,
};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::PathBuf};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub version: u32,
    pub excluded_apps: crate::app_exclusions::Book,
    pub custom_groups: crate::custom_groups::Book,
    pub preview_width: i32,
    pub layout: Mode,
    pub docking: Options,
    pub auto_hide: bool,
    pub pause_fullscreen: bool,
    pub add_all_on_startup: bool,
    pub automatic_updates: bool,
    pub hover_peek: bool,
    pub preview_sizes: crate::preview_size::Settings,
    pub background: Option<crate::panel_background::Background>,
    pub background_swatches: Vec<crate::panel_background::Background>,
    pub monitor: Option<String>,
    pub list_visible: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            excluded_apps: Default::default(),
            custom_groups: Default::default(),
            preview_width: crate::sidebar_layout::PREVIEW_WIDTH,
            layout: Mode::Previews,
            docking: Options::default(),
            auto_hide: false,
            pause_fullscreen: true,
            add_all_on_startup: true,
            automatic_updates: true,
            hover_peek: true,
            preview_sizes: Default::default(),
            background: None,
            background_swatches: Vec::new(),
            monitor: None,
            list_visible: true,
        }
    }
}
impl Preferences {
    /// Retire versioned package paths without changing any window lifetime or layout.
    fn migrate_app_identities(&mut self) {
        fn migrate(value: &mut String) {
            let key = crate::app_identity::key(value);
            if key.starts_with("msix:") {
                *value = key;
            }
        }
        let mut excluded = std::collections::HashSet::new();
        for entry in &mut self.excluded_apps.0 {
            migrate(&mut entry.path);
        }
        self.excluded_apps
            .0
            .retain(|e| !e.path.starts_with("msix:") || excluded.insert(e.path.clone()));
        for group in &mut self.custom_groups.groups {
            for app in &mut group.apps {
                migrate(&mut app.app_key);
            }
            let mut apps = std::collections::HashSet::new();
            group
                .apps
                .retain(|a| !a.app_key.starts_with("msix:") || apps.insert(a.app_key.clone()));
            for entry in &mut group.entries {
                migrate(&mut entry.app_key);
            }
        }
        for entry in &mut self.custom_groups.app_layouts {
            migrate(&mut entry.app_key);
        }
    }
    fn validate(&self) -> Result<(), String> {
        self.custom_groups.validate()?;
        self.excluded_apps.validate()?;
        self.preview_sizes.validate()?;
        if self.version != 1 {
            return Err("Unsupported preferences version".into());
        }
        if !(108..=4096).contains(&self.preview_width) {
            return Err("Invalid saved panel width".into());
        }
        if self.background_swatches.len() > 12 {
            return Err("Too many saved colors".into());
        }
        for swatch in &self.background_swatches {
            swatch.validate()?;
        }
        if let Some(background) = self.background {
            background.validate()?;
        }
        if let Target::Custom(v) = self.docking.target {
            Target::parse(&v.to_string())?;
        }
        Ok(())
    }
}
pub struct Store {
    path: PathBuf,
    last: Option<Preferences>,
    original: Option<Vec<u8>>,
    blocked: Option<String>,
}
impl Store {
    pub fn open(path: PathBuf) -> (Self, Preferences, Option<String>) {
        let bytes = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Self::failed(path, None, e.to_string()),
        };
        let Some(raw) = bytes else {
            return (
                Self {
                    path,
                    last: None,
                    original: None,
                    blocked: None,
                },
                Preferences::default(),
                None,
            );
        };
        let decoded = serde_json::from_slice::<Preferences>(&raw)
            .map_err(|e| e.to_string())
            .and_then(|mut prefs| {
                let before = prefs.clone();
                prefs.migrate_app_identities();
                prefs.validate()?;
                if prefs != before {
                    backups::preserve(&path, "migration", &raw)?;
                }
                Ok(prefs)
            });
        match decoded {
            Ok(prefs) => (
                Self {
                    path,
                    last: Some(prefs.clone()),
                    original: Some(raw),
                    blocked: None,
                },
                prefs,
                None,
            ),
            Err(error) => Self::failed(path, Some(raw), error),
        }
    }
    fn failed(
        path: PathBuf,
        raw: Option<Vec<u8>>,
        error: String,
    ) -> (Self, Preferences, Option<String>) {
        let backup_error = raw
            .as_ref()
            .and_then(|bytes| backups::preserve(&path, "unreadable", bytes).err());
        let message = format!("Preferences could not be loaded. Existing settings are protected; saving is disabled until the file is restored or corrected and SideStage restarted. {error}{}", backup_error.map(|e| format!("; backup also failed: {e}")).unwrap_or_default());
        (
            Self {
                path,
                last: None,
                original: raw,
                blocked: Some(message.clone()),
            },
            Preferences::default(),
            Some(message),
        )
    }
    pub fn save(&mut self, prefs: &Preferences) -> Result<(), String> {
        if let Some(reason) = &self.blocked {
            return Err(reason.clone());
        }
        prefs.validate()?;
        if self.last.as_ref() == Some(prefs) {
            return Ok(());
        }
        let current = match fs::read(&self.path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("Read current preferences before save: {e}")),
        };
        if current != self.original {
            return Err("Preferences changed outside this SideStage session; saving stopped to preserve them. Restart SideStage to reload the file.".into());
        }
        if let Some(bytes) = &current {
            backups::preserve(&self.path, "previous", bytes)?;
        }
        fs::create_dir_all(self.path.parent().ok_or("Preferences path has no parent")?)
            .map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(prefs).map_err(|e| e.to_string())?;
        let mut file = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        use std::os::windows::ffi::OsStrExt;
        let from = tmp
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let to = self
            .path
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        if unsafe {
            windows_sys::Win32::Storage::FileSystem::MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                windows_sys::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING
                    | windows_sys::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(crate::platform::err("Save preferences"));
        }
        self.original = Some(bytes);
        self.last = Some(prefs.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_survive_reopen_and_atomic_replace_without_changing_recovery() {
        let dir = std::env::temp_dir().join(format!(
            "stage-prefs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("preferences.json");
        let recovery = dir.join("recovery.json");
        fs::write(&recovery, b"untouched recovery").unwrap();
        let (mut store, defaults, warning) = Store::open(path.clone());
        assert!(warning.is_none());
        assert_eq!(defaults, Preferences::default());
        let mut expected = Preferences {
            preview_width: 444,
            layout: Mode::Icons,
            docking: Options {
                side: crate::panel_geometry::Side::Right,
                target: Target::Custom(2.5),
            },
            auto_hide: true,
            hover_peek: false,
            add_all_on_startup: false,
            preview_sizes: crate::preview_size::Settings {
                hover_percent: 150,
                flyout_percent: 75,
            },
            background: Some(crate::panel_background::Background {
                color: 0x123456,
                opacity: 40,
            }),
            background_swatches: vec![crate::panel_background::Background {
                color: 0xaabbcc,
                opacity: 65,
            }],
            monitor: Some("display-device".into()),
            list_visible: false,
            ..Default::default()
        };
        expected
            .excluded_apps
            .add(crate::app_exclusions::Entry {
                name: "Editor".into(),
                path: r"C:\Apps\Editor.exe".into(),
            })
            .unwrap();
        expected
            .custom_groups
            .create(
                "Work",
                vec![crate::custom_groups::Entry {
                    title: "Fixture".into(),
                    marker: "StageManagerPrototype.Workspace.test".into(),
                    app_key: "fixture".into(),
                    layout: crate::model::SavedWindow {
                        hwnd: 1,
                        pid: 2,
                        process_created: 3,
                        property: "StageManagerPrototype.session".into(),
                        flags: 0,
                        show: 1,
                        min: [0; 2],
                        max: [0; 2],
                        normal: [20, 20, 820, 620],
                        normal_screen: Some([20, 20, 820, 620]),
                        frame: Some([20, 20, 820, 620]),
                        region: None,
                    },
                }],
            )
            .unwrap();
        expected.custom_groups.groups[0].apps = vec![crate::custom_groups::AppMember {
            name: "Editor".into(),
            app_key: r"C:\Apps\Editor.exe".into(),
        }];
        store.save(&expected).unwrap();
        let (_, loaded, warning) = Store::open(path.clone());
        assert!(warning.is_none());
        assert_eq!(loaded, expected);
        expected.preview_width = 520;
        store.save(&expected).unwrap();
        assert_eq!(Store::open(path.clone()).1, expected);
        assert_eq!(fs::read(&recovery).unwrap(), b"untouched recovery");
        assert!(!path.with_extension("json.tmp").exists());
        fs::remove_file(path).unwrap();
        fs::remove_file(recovery).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn validation_preserves_defaults_and_rejects_invalid_saved_values() {
        let partial: Preferences =
            serde_json::from_str(r#"{"version":1,"preview_width":380,"docking":{"side":"right"}}"#)
                .unwrap();
        assert_eq!(partial.docking.target, Target::Narrow);
        assert_eq!(partial.layout, Mode::Previews);
        assert_eq!(partial.preview_sizes, Default::default());
        assert!(partial.add_all_on_startup);
        assert!(partial.excluded_apps.0.is_empty());
        partial.validate().unwrap();
        let mut invalid = Preferences {
            preview_width: 1,
            ..Default::default()
        };
        assert!(invalid.validate().is_err());
        invalid.preview_width = 260;
        invalid.version = 99;
        assert!(invalid.validate().is_err());
        invalid.version = 1;
        invalid.preview_sizes.hover_percent = 201;
        assert!(invalid.validate().is_err());
        invalid.preview_sizes = Default::default();
        invalid.docking.target = Target::Custom(100.);
        assert!(invalid.validate().is_err());
    }
    #[test]
    fn failed_atomic_save_can_be_retried_without_touching_recovery() {
        let dir = std::env::temp_dir().join(format!(
            "stage-settings-retry-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("preferences.json");
        let recovery = dir.join("recovery.json");
        fs::write(&recovery, b"recovery remains intact").unwrap();
        let (mut store, _, _) = Store::open(path.clone());
        fs::create_dir(&path).unwrap();
        let prefs = Preferences {
            hover_peek: false,
            ..Default::default()
        };
        assert!(store.save(&prefs).is_err());
        fs::remove_dir(&path).unwrap();
        store.save(&prefs).unwrap();
        assert_eq!(Store::open(path).1, prefs);
        assert_eq!(fs::read(recovery).unwrap(), b"recovery remains intact");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn malformed_preferences_fall_back_without_rewriting_the_file() {
        let path =
            std::env::temp_dir().join(format!("bad-stage-prefs-{}.json", std::process::id()));
        fs::write(&path, b"invalid JSON").unwrap();
        let (_, prefs, warning) = Store::open(path.clone());
        assert_eq!(prefs, Preferences::default());
        assert!(warning.is_some());
        assert_eq!(fs::read(&path).unwrap(), b"invalid JSON");
        fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod update_defaults {
    #[test]
    fn legacy_preferences_keep_auto_update_default_on() {
        let p: super::Preferences = serde_json::from_str("{}").unwrap();
        assert!(p.automatic_updates);
        let p: super::Preferences = serde_json::from_str(r#"{"automatic_updates":false}"#).unwrap();
        assert!(!p.automatic_updates);
    }
}

#[cfg(test)]
mod backend_migration_tests {
    use super::*;
    #[test]
    fn old_backend_choices_load_without_resetting_groups_or_other_preferences() {
        let mut expected = Preferences {
            preview_width: 377,
            layout: Mode::Icons,
            hover_peek: false,
            ..Default::default()
        };
        expected
            .custom_groups
            .create_mixed(
                "Work",
                vec![],
                vec![crate::custom_groups::AppMember {
                    name: "Editor".into(),
                    app_key: r"C:\Apps\editor.exe".into(),
                }],
            )
            .unwrap();
        expected
            .excluded_apps
            .add(crate::app_exclusions::Entry {
                name: "Other".into(),
                path: r"C:\Apps\other.exe".into(),
            })
            .unwrap();
        for old in ["wgc", "dwm"] {
            let mut json = serde_json::to_value(&expected).unwrap();
            json["backend"] = old.into();
            let loaded: Preferences = serde_json::from_value(json).unwrap();
            loaded.validate().unwrap();
            assert_eq!(loaded, expected);
            assert!(serde_json::to_value(&loaded)
                .unwrap()
                .get("backend")
                .is_none());
        }
    }
    #[test]
    fn store_reads_legacy_wgc_and_next_settings_write_retires_field_without_touching_recovery() {
        let directory = std::env::temp_dir().join(format!(
            "sidestage-backend-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("preferences.json");
        let recovery = directory.join("recovery.json");
        fs::write(&recovery, b"independent recovery data").unwrap();
        fs::write(&path, br#"{"version":1,"backend":"wgc","layout":"icons","preview_width":380,"hover_peek":false}"#).unwrap();
        let (mut store, mut prefs, warning) = Store::open(path.clone());
        assert!(warning.is_none());
        assert_eq!(prefs.preview_width, 380);
        assert_eq!(prefs.layout, Mode::Icons);
        assert!(!prefs.hover_peek);
        prefs.auto_hide = true;
        store.save(&prefs).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(json.get("backend").is_none());
        assert_eq!(Store::open(path.clone()).1, prefs);
        assert_eq!(fs::read(&recovery).unwrap(), b"independent recovery data");
        fs::remove_file(&path).unwrap();
        fs::remove_file(&recovery).unwrap();
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[cfg(test)]
mod package_migration_tests {
    use super::*;
    use crate::custom_groups::{AppMember, Entry};
    const OLD: &str = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1201.5006.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe";
    const NEW: &str = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1209.2770.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe";
    #[test]
    fn store_migrates_package_rules_exclusions_and_slots_without_changing_layout_or_recovery() {
        let directory = std::env::temp_dir().join(format!(
            "sidestage-package-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("preferences.json");
        let recovery = directory.join("recovery.json");
        fs::write(&recovery, b"original recovery journal").unwrap();
        let layout: crate::model::SavedWindow = serde_json::from_value(serde_json::json!({"hwnd":10,"pid":20,"process_created":30,"property":"StageManagerPrototype.fixture","flags":0,"show":1,"min":[0,0],"max":[0,0],"normal":[30,40,830,640],"frame":[30,40,830,640]})).unwrap();
        let slot = Entry {
            title: "Saved window".into(),
            marker: "StageManagerPrototype.Workspace.fixture".into(),
            app_key: OLD.into(),
            layout: layout.clone(),
        };
        let mut original = Preferences {
            preview_width: 380,
            hover_peek: false,
            ..Default::default()
        };
        let exact = original
            .custom_groups
            .create("Specific", vec![slot.clone()])
            .unwrap();
        let all = original
            .custom_groups
            .create_mixed(
                "App",
                vec![],
                vec![AppMember {
                    name: "ChatGPT".into(),
                    app_key: OLD.into(),
                }],
            )
            .unwrap();
        original.custom_groups.app_layouts.push(slot.clone());
        original
            .excluded_apps
            .add(crate::app_exclusions::Entry {
                name: "ChatGPT".into(),
                path: OLD.into(),
            })
            .unwrap();
        let mut json = serde_json::to_value(&original).unwrap();
        // Previously distinct version paths collapse into one app rule, not duplicated memberships.
        json["custom_groups"]["groups"][1]["apps"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"name":"New ChatGPT", "app_key":NEW}));
        json["excluded_apps"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"name":"New ChatGPT","path":NEW}));
        json["backend"] = "wgc".into();
        fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        let (mut store, mut loaded, warning) = Store::open(path.clone());
        assert!(warning.is_none(), "{warning:?}");
        assert_eq!(loaded.preview_width, 380);
        assert!(!loaded.hover_peek);
        let group = loaded.custom_groups.group(exact).unwrap();
        assert_eq!(group.entries[0].layout, layout);
        assert_eq!(group.entries[0].marker, slot.marker);
        assert_eq!(group.entries[0].title, slot.title);
        assert_eq!(group.entries[0].app_key, crate::app_identity::key(NEW));
        assert!(group.apps.is_empty());
        assert_eq!(loaded.custom_groups.app_layouts[0].layout, layout);
        assert_eq!(loaded.custom_groups.group(all).unwrap().apps.len(), 1);
        assert!(loaded.custom_groups.group(all).unwrap().covers(NEW));
        assert_eq!(loaded.excluded_apps.0.len(), 1);
        assert!(loaded.excluded_apps.contains(NEW));
        loaded.auto_hide = true;
        store.save(&loaded).unwrap();
        let persisted = fs::read_to_string(&path).unwrap();
        assert!(!persisted.contains("26.1201"));
        assert!(!persisted.contains("backend"));
        assert_eq!(Store::open(path.clone()).1, loaded);
        assert_eq!(fs::read(&recovery).unwrap(), b"original recovery journal");
        fs::remove_file(path).unwrap();
        fs::remove_file(recovery).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(test)]
mod fullscreen_preferences_tests {
    use super::*;
    #[test]
    fn missing_fullscreen_preference_defaults_on_but_explicit_off_survives() {
        let old: Preferences = serde_json::from_str("{}").unwrap();
        assert!(old.pause_fullscreen);
        let chosen = Preferences {
            pause_fullscreen: false,
            auto_hide: true,
            ..old
        };
        let reopened: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&chosen).unwrap()).unwrap();
        assert_eq!(reopened, chosen);
        assert!(reopened.auto_hide);
        assert!(!reopened.pause_fullscreen);
        let explicit: Preferences = serde_json::from_str(r#"{"pause_fullscreen":false}"#).unwrap();
        assert!(!explicit.pause_fullscreen);
    }
}

#[cfg(test)]
mod protection_tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "sidestage-pref-protection-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn path(&self) -> PathBuf {
            self.0.join("preferences.json")
        }
        fn snapshots(&self) -> Vec<Vec<u8>> {
            fs::read_dir(self.path().with_extension("backups"))
                .unwrap()
                .map(|e| fs::read(e.unwrap().path()).unwrap())
                .collect()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn named() -> Preferences {
        let mut prefs = Preferences::default();
        prefs
            .custom_groups
            .create_mixed(
                "Main",
                vec![],
                vec![crate::custom_groups::AppMember {
                    name: "Editor".into(),
                    app_key: r"C:\Apps\Editor.exe".into(),
                }],
            )
            .unwrap();
        prefs
    }
    #[test]
    fn corrupt_invalid_and_future_settings_are_preserved_and_cannot_be_overwritten_by_defaults() {
        for raw in [
            b"{bad json".as_slice(),
            br#"{"version":99,"custom_groups":{"groups":[]}}"#,
            br#"{"preview_width":1}"#,
        ] {
            let fixture = Fixture::new();
            let path = fixture.path();
            fs::write(&path, raw).unwrap();
            let recovery = fixture.0.join("recovery.json");
            fs::write(&recovery, b"journal untouched").unwrap();
            let (mut store, defaults, warning) = Store::open(path.clone());
            assert!(warning.unwrap().contains("saving is disabled"));
            assert!(fixture.snapshots().iter().any(|b| b == raw));
            assert!(store.save(&defaults).is_err());
            assert!(store.save(&named()).is_err());
            assert_eq!(fs::read(&path).unwrap(), raw);
            assert_eq!(fs::read(recovery).unwrap(), b"journal untouched");
            assert!(!path.with_extension("json.tmp").exists());
        }
    }
    #[test]
    fn migration_snapshots_exact_original_bytes_before_any_save_and_keeps_groups() {
        let fixture = Fixture::new();
        let path = fixture.path();
        let mut prefs = named();
        prefs.custom_groups.groups[0].apps[0].app_key=r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1201.5006.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe".into();
        let mut json = serde_json::to_value(&prefs).unwrap();
        json["unknown_future_field"] = 42.into();
        let raw = serde_json::to_vec_pretty(&json).unwrap();
        fs::write(&path, &raw).unwrap();
        let (mut store, mut loaded, warning) = Store::open(path.clone());
        assert!(warning.is_none());
        assert_eq!(fs::read(&path).unwrap(), raw);
        assert!(fixture.snapshots().contains(&raw));
        assert!(loaded.custom_groups.groups[0].apps[0]
            .app_key
            .starts_with("msix:"));
        assert_eq!(loaded.custom_groups.groups[0].name, "Main");
        loaded.auto_hide = !loaded.auto_hide;
        store.save(&loaded).unwrap();
        assert!(fixture.snapshots().contains(&raw));
        assert_eq!(Store::open(path).1, loaded);
    }
    #[test]
    fn backup_failure_blocks_migration_and_replacement_without_touching_source() {
        let fixture = Fixture::new();
        let path = fixture.path();
        let raw = serde_json::to_vec(&named()).unwrap();
        fs::write(&path, &raw).unwrap();
        let (mut store, mut prefs, warning) = Store::open(path.clone());
        assert!(warning.is_none());
        let obstruction = path.with_extension("backups");
        fs::write(&obstruction, b"obstruction").unwrap();
        prefs.auto_hide = !prefs.auto_hide;
        assert!(store.save(&prefs).is_err());
        assert_eq!(fs::read(&path).unwrap(), raw);
        fs::remove_file(&obstruction).unwrap();
        store.save(&prefs).unwrap();
        let legacy=String::from_utf8(raw).unwrap().replace(r"C:\\Apps\\Editor.exe",r"C:\\Program Files\\WindowsApps\\OpenAI.Codex_26.1201.5006.0_x64__2p2nqsd0c76g0\\app\\ChatGPT.exe");
        assert!(legacy.contains("WindowsApps"));
        fs::remove_dir_all(&obstruction).unwrap();
        fs::write(&obstruction, b"obstruction").unwrap();
        fs::write(&path, legacy.as_bytes()).unwrap();
        let (mut protected, defaults, warning) = Store::open(path.clone());
        assert!(warning.is_some());
        assert!(protected.save(&defaults).is_err());
        assert_eq!(fs::read(&path).unwrap(), legacy.as_bytes());
    }
    #[test]
    fn auto_hide_toggles_save_both_states_without_duplicate_snapshots() {
        let fixture = Fixture::new();
        let path = fixture.path();
        let prefs = named();
        fs::write(&path, serde_json::to_vec_pretty(&prefs).unwrap()).unwrap();
        let (mut store, mut current, warning) = Store::open(path.clone());
        assert!(warning.is_none());
        for enabled in [true, false, true, false] {
            current.auto_hide = enabled;
            store.save(&current).unwrap();
            assert_eq!(Store::open(path.clone()).1.auto_hide, enabled);
        }
        let snapshots = fixture.snapshots();
        assert_eq!(snapshots.len(), 2);
        let values = snapshots
            .iter()
            .map(|b| serde_json::from_slice::<Preferences>(b).unwrap().auto_hide)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(values, std::collections::HashSet::from([true, false]));
    }
    #[test]
    fn externally_modified_file_is_not_overwritten_and_restart_reloads_it() {
        let fixture = Fixture::new();
        let path = fixture.path();
        let raw = serde_json::to_vec(&named()).unwrap();
        fs::write(&path, &raw).unwrap();
        let (mut store, mut prefs, _) = Store::open(path.clone());
        let mut external = prefs.clone();
        external.preview_width = 444;
        let changed = serde_json::to_vec(&external).unwrap();
        fs::write(&path, &changed).unwrap();
        prefs.auto_hide = !prefs.auto_hide;
        assert!(store.save(&prefs).unwrap_err().contains("changed outside"));
        assert_eq!(fs::read(&path).unwrap(), changed);
        assert_eq!(Store::open(path).1, external);
    }
    #[test]
    fn failed_session_cannot_save_after_file_repair_but_restart_can() {
        let fixture = Fixture::new();
        let path = fixture.path();
        fs::write(&path, b"broken").unwrap();
        let (mut failed, _, _) = Store::open(path.clone());
        let raw = serde_json::to_vec(&named()).unwrap();
        fs::write(&path, &raw).unwrap();
        assert!(failed.save(&Preferences::default()).is_err());
        assert_eq!(fs::read(&path).unwrap(), raw);
        let (mut restarted, mut prefs, warning) = Store::open(path.clone());
        assert!(warning.is_none());
        prefs.auto_hide = !prefs.auto_hide;
        restarted.save(&prefs).unwrap();
        assert_eq!(Store::open(path).1, prefs);
    }
    #[test]
    fn ordinary_saves_back_up_previous_groups_and_bound_rotation_without_removing_migration_copy() {
        let fixture = Fixture::new();
        let path = fixture.path();
        let mut prefs = named();
        let raw = serde_json::to_vec(&prefs).unwrap();
        fs::write(&path, &raw).unwrap();
        backups::preserve(&path, "migration", &raw).unwrap();
        backups::preserve(&path, "migration", &raw).unwrap();
        let unrelated = path
            .with_extension("backups")
            .join("previous-not-owned.json");
        fs::write(&unrelated, b"unrelated file").unwrap();
        let (mut store, _, _) = Store::open(path.clone());
        for i in 0..14 {
            prefs.preview_width = 300 + i;
            store.save(&prefs).unwrap();
        }
        assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated file");
        fs::remove_file(unrelated).unwrap();
        let snapshots = fixture.snapshots();
        assert_eq!(snapshots.len(), 9);
        assert!(snapshots.contains(&raw));
        for bytes in snapshots {
            let saved: Preferences = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(saved.custom_groups.groups[0].name, "Main");
        }
    }
}
