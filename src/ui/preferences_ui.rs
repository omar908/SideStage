//! Save user choices only, never transient recovery/window membership.
use super::*;
impl App {
    pub(super) unsafe fn save_preferences(&mut self) {
        if self.preference_store.is_none() {
            return;
        }
        let index = SendMessageW(self.control(MONITOR), CB_GETCURSEL, 0, 0) as usize;
        let monitor = self
            .monitors
            .get(index)
            .map(|m| m.label.clone())
            .or_else(|| self.preferred_monitor.clone());
        let prefs = crate::preferences::Preferences {
            custom_groups: self.custom_groups.clone(),
            preview_width: self.preview_width.clamp(108, 4096),
            layout: self.sidebar_mode,
            docking: self.panel,
            auto_hide: self.auto_hide.enabled,
            hover_peek: self.hover_peek,
            preview_sizes: self.preview_sizes,
            background: self.background,
            background_swatches: self.background_swatches.clone(),
            backend: self.backend,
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
            if let Err(e) = store.save(&prefs) {
                self.notice = format!("Preferences were not saved: {e}");
                self.sync_diagnostics();
            }
        }
    }
}
