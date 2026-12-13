//! Save user choices only, never transient recovery/window membership.
use super::*;
impl App {
    pub(super) unsafe fn save_preferences(&mut self) {
        if let Err(e) = self.save_preferences_result() {
            self.notice = format!("Preferences were not saved: {e}");
            self.sync_diagnostics();
        }
        self.sync_settings();
    }
    pub(super) unsafe fn save_preferences_result(&mut self) -> Result<(), String> {
        let result = self.persist_preferences();
        self.settings_save_error = result.as_ref().err().cloned();
        result
    }
    unsafe fn persist_preferences(&mut self) -> Result<(), String> {
        if self.preference_store.is_none() {
            return Ok(());
        }
        let index = SendMessageW(self.control(MONITOR), CB_GETCURSEL, 0, 0) as usize;
        let monitor = self
            .monitors
            .get(index)
            .map(|m| m.label.clone())
            .or_else(|| self.preferred_monitor.clone());
        let prefs = crate::preferences::Preferences {
            custom_groups: self.custom_groups.clone(),
            excluded_apps: self.excluded_apps.clone(),
            preview_width: self.preview_width.clamp(108, 4096),
            layout: self.sidebar_mode,
            docking: self.panel,
            auto_hide: self.auto_hide.enabled,
            pause_fullscreen: self.fullscreen_pause.enabled,
            add_all_on_startup: self.add_all_on_startup,
            automatic_updates: self.automatic_updates,
            hover_peek: self.hover_peek,
            preview_sizes: self.preview_sizes,
            background: self.background,
            background_swatches: self.background_swatches.clone(),
            monitor,
            list_visible: self
                .overview
                .as_ref()
                .map(|w| w.list_visible())
                .unwrap_or(self.overview_list_visible),
            ..Default::default()
        };
        self.preferred_monitor = prefs.monitor.clone();
        self.overview_list_visible = prefs.list_visible;
        if let Some(store) = self.preference_store.as_mut() {
            store.save(&prefs)?;
        }
        Ok(())
    }
}
