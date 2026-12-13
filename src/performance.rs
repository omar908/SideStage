//! Explicit fixture-only performance runs; never load user preferences or recovery files.
use std::path::PathBuf;
#[derive(Clone, Debug)]
pub struct Config {
    pub backend: crate::preview::Backend,
    pub icons: bool,
    pub sources_only: bool,
    pub count: usize,
    pub seconds: u64,
    pub interval: u32,
    pub directory: PathBuf,
}
impl Config {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        if args.len() != 6 {
            return Err("Expected: --perf-benchmark dwm|wgc|sources previews|icons COUNT SECONDS INTERVAL_MS ABSOLUTE_OUTPUT_DIRECTORY".into());
        }
        let (backend, sources_only) = match args[0].as_str() {
            "dwm" => (crate::preview::Backend::Dwm, false),
            "wgc" => (crate::preview::Backend::Wgc, false),
            "sources" => (crate::preview::Backend::Dwm, true),
            _ => return Err("Invalid performance backend".into()),
        };
        let icons = match args[1].as_str() {
            "icons" => true,
            "previews" => false,
            _ => return Err("Invalid layout".into()),
        };
        let count = args[2].parse::<usize>().map_err(|e| e.to_string())?;
        let seconds = args[3].parse::<u64>().map_err(|e| e.to_string())?;
        let interval = args[4].parse::<u32>().map_err(|e| e.to_string())?;
        let directory = PathBuf::from(&args[5]);
        if count > 32
            || !(15..=120).contains(&seconds)
            || !(33..=2000).contains(&interval)
            || !directory.is_absolute()
        {
            return Err("Benchmark limits: 0..32 sources, 15..120 seconds, 33..2000 ms, absolute output directory".into());
        }
        Ok(Self {
            backend,
            icons,
            sources_only,
            count,
            seconds,
            interval,
            directory,
        })
    }
    pub fn preferences(&self) -> crate::preferences::Preferences {
        crate::preferences::Preferences {
            layout: if self.icons {
                crate::sidebar_layout::Mode::Icons
            } else {
                crate::sidebar_layout::Mode::Previews
            },
            backend: self.backend,
            preview_width: 240,
            automatic_updates: false,
            hover_peek: false,
            add_all_on_startup: false,
            ..Default::default()
        }
    }
    pub fn snapshot(
        &self,
        file: &str,
        guard: Option<u32>,
        sources: Option<u32>,
        statuses: Vec<String>,
        panel_visible: Option<bool>,
    ) -> Result<(), String> {
        std::fs::write(self.directory.join(file), serde_json::to_vec_pretty(&serde_json::json!({
            "pid":std::process::id(), "guard":guard, "sources":sources, "count":self.count,
            "backend":format!("{:?}",self.backend), "icons":self.icons, "sources_only":self.sources_only,
            "renderer_status":statuses, "panel_visible":panel_visible
        })).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
}
pub fn run(args: &[String]) -> Result<(), String> {
    let config = Config::parse(args)?;
    // Refuse reuse: measurement output cannot overwrite user data or an earlier run.
    std::fs::create_dir(&config.directory)
        .map_err(|e| format!("Create fresh benchmark directory: {e}"))?;
    let _lock = crate::recovery::instance_lock()?;
    crate::platform::enable_dpi();
    let sources = if config.count == 0 {
        None
    } else {
        Some(crate::demo::Sources::configured(
            config.count,
            config.interval,
        )?)
    };
    let pid = sources.as_ref().map(|s| s.0.id());
    if config.sources_only {
        config.snapshot("ready.json", None, pid, vec![], None)?;
        std::thread::sleep(std::time::Duration::from_secs(config.seconds));
        config.snapshot("finished.json", None, pid, vec![], None)?;
        Ok(())
    } else {
        let path = config.directory.join("recovery.json");
        crate::ui::run_performance(path, pid, config)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn benchmark_preferences_disable_network_startup_and_saved_user_state() {
        let args = ["wgc", "icons", "4", "35", "66", r"C:\temp\unique-perf-run"].map(String::from);
        let preferences = Config::parse(&args).unwrap().preferences();
        assert!(
            !preferences.automatic_updates
                && !preferences.add_all_on_startup
                && !preferences.hover_peek
        );
        assert_eq!(preferences.layout, crate::sidebar_layout::Mode::Icons);
        assert_eq!(preferences.backend, crate::preview::Backend::Wgc);
        assert!(
            preferences.custom_groups.groups.is_empty() && preferences.excluded_apps.0.is_empty()
        );
    }
    #[test]
    fn benchmark_requires_explicit_bounded_settings_and_fresh_absolute_output() {
        let args = ["wgc", "icons", "4", "35", "66", r"C:\temp\unique-perf-run"].map(String::from);
        let config = Config::parse(&args).unwrap();
        assert!(config.icons);
        assert_eq!(config.backend, crate::preview::Backend::Wgc);
        for (field, value) in [
            (0, "invalid"),
            (1, "invalid"),
            (2, "33"),
            (3, "0"),
            (4, "1"),
            (5, "relative"),
        ] {
            let mut bad = args.clone();
            bad[field] = value.into();
            assert!(Config::parse(&bad).is_err());
        }
    }
}
