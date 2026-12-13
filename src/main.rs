#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod activation_bounds;
mod adaptive_layout;
mod app_exclusions;
mod app_identity;
#[cfg(windows)]
mod appearance;
mod auto_hide;
#[cfg(windows)]
mod backdrop;
#[cfg(windows)]
mod blur_peer;
#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod cards;
#[cfg(windows)]
mod color_picker;
#[cfg(windows)]
mod controls;
mod custom_groups;
#[cfg(windows)]
mod demo;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod desktop_icon;
mod desktop_view;
#[cfg(windows)]
mod detail_preview;
#[cfg(windows)]
mod diagnostics;
#[cfg(windows)]
mod dialogs;
#[cfg(windows)]
mod dock;
#[cfg(windows)]
mod drag_preview;
mod enrollment;
mod focus_flow;
#[cfg(windows)]
mod geometry;
mod group_drag;
#[cfg(windows)]
mod group_icon;
mod groups;
#[cfg(windows)]
mod launch;
#[cfg(windows)]
mod membership_editor;
mod membership_model;
#[cfg(windows)]
mod modal_owner;
mod model;
#[cfg(windows)]
mod paint_alpha;
mod panel_background;
mod panel_geometry;
mod parking;
#[cfg(windows)]
mod peek;
mod peek_model;
#[cfg(windows)]
mod performance;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod preferences;
#[cfg(windows)]
mod preview;
mod preview_size;
#[cfg(windows)]
mod recovery;
#[cfg(windows)]
mod replacement_picker;
#[cfg(windows)]
mod screen_sampler;
#[cfg(windows)]
mod sections;
#[cfg(windows)]
mod settings_model;
#[cfg(windows)]
mod settings_window;
mod sidebar;
mod sidebar_layout;
#[cfg(windows)]
mod smoke;
#[cfg(windows)]
mod spatial;
mod spatial_model;
mod spread_model;
#[cfg(windows)]
mod start_with_windows;
mod startup;
#[cfg(windows)]
mod system_clock;
#[cfg(windows)]
mod title_tooltip;
mod tracking;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod update_install;
#[cfg(windows)]
mod update_window;
#[cfg(windows)]
mod updater;
mod watchdog;
mod window_actions;
#[cfg(windows)]
mod window_events;
mod window_exclusions;

fn main() {
    #[cfg(windows)]
    {
        let mode = launch::Mode::from_argument(std::env::args().nth(1).as_deref());
        launch::attach_console(mode);
        if let Err(error) = run() {
            launch::report_error(mode, &error);
            std::process::exit(1);
        }
    }
    #[cfg(not(windows))]
    eprintln!("SideStage requires Windows 10/11.");
}

#[cfg(windows)]
fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--startup") && !start_with_windows::allows_startup()? {
        return Ok(());
    }
    match args.get(1).map(String::as_str) {
        Some("--register-startup") => start_with_windows::register_installed(),
        Some("--apply-update") => update_install::apply(&args[2..]),
        Some("--demo") => demo::run(),
        Some("--perf-benchmark") => performance::run(&args[2..]),
        Some("--perf-fixture") => {
            if args.len() != 4 {
                return Err("Expected --perf-fixture COUNT INTERVAL_MS".into());
            }
            let count: usize = args[2].parse().map_err(|_| "Invalid fixture count")?;
            let interval: u32 = args[3].parse().map_err(|_| "Invalid fixture interval")?;
            if !(1..=32).contains(&count) || !(33..=2000).contains(&interval) {
                return Err("Fixture parameters out of range".into());
            }
            demo::run_configured(count, interval)
        }
        Some("--guard") => recovery::guard(&args[2..]),
        Some("--smoke-test") => {
            let _lock = recovery::instance_lock()?;
            smoke::run()
        }
        Some("--test-worker") => smoke::worker(&args[2..]),
        Some("--help") => {
            println!("SideStage [--recover | --smoke-test | --idle-benchmark | --live-benchmark | --demo]\nRun without arguments for the sidebar. Start with Windows is opt-in. Optional HTTPS update checks; installation asks first.");
            Ok(())
        }
        None
        | Some("--startup")
        | Some("--recover")
        | Some("--idle-benchmark")
        | Some("--live-benchmark") => {
            let _lock = recovery::instance_lock()?;
            platform::enable_dpi();
            let path = recovery::default_path()?;
            recovery::recover_file(&path)?;
            if args.get(1).is_some_and(|a| a == "--recover") {
                return Ok(());
            }
            let demos = if args.get(1).is_some_and(|a| a == "--live-benchmark") {
                Some(demo::Sources::start()?)
            } else {
                None
            };
            ui::run(
                path,
                args.get(1).is_some_and(|a| a.ends_with("benchmark")),
                demos.as_ref().map(|d| d.0.id()),
            )
        }
        _ => Err("Unknown argument; use --help".into()),
    }
}
