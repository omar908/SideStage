//! Versioned UI preferences, independent of recovery and executable locations.
use crate::{
    panel_geometry::{Options, Target},
    preview::Backend,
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
    pub add_all_on_startup: bool,
    pub automatic_updates: bool,
    pub hover_peek: bool,
    pub preview_sizes: crate::preview_size::Settings,
    pub background: Option<crate::panel_background::Background>,
    pub background_swatches: Vec<crate::panel_background::Background>,
    pub backend: Backend,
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
            add_all_on_startup: true,
            automatic_updates: true,
            hover_peek: true,
            preview_sizes: Default::default(),
            background: None,
            background_swatches: Vec::new(),
            backend: Backend::Dwm,
            monitor: None,
            list_visible: true,
        }
    }
}
impl Preferences {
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
}
impl Store {
    pub fn open(path: PathBuf) -> (Self, Preferences, Option<String>) {
        let result = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Preferences>(&bytes)
                .map_err(|e| e.to_string())
                .and_then(|p| {
                    p.validate()?;
                    Ok(Some(p))
                }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        };
        match result {
            Ok(saved) => (
                Self {
                    path,
                    last: saved.clone(),
                },
                saved.unwrap_or_default(),
                None,
            ),
            Err(e) => (
                Self { path, last: None },
                Preferences::default(),
                Some(format!(
                    "Preferences could not be loaded; using defaults: {e}"
                )),
            ),
        }
    }
    pub fn save(&mut self, prefs: &Preferences) -> Result<(), String> {
        prefs.validate()?;
        if self.last.as_ref() == Some(prefs) {
            return Ok(());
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
            backend: Backend::Wgc,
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
        fs::remove_dir(dir).unwrap();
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
