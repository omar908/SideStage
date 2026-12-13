//! Event-driven app-rule reconciliation. Discovery happens on explicit group activation.
use super::*;
impl App {
    pub(super) unsafe fn sync_app_memberships(&mut self) -> Result<(), String> {
        if !self.custom_groups.groups.iter().any(|g| !g.apps.is_empty()) {
            return Ok(());
        }
        for group in &mut self.custom_groups.groups {
            let apps = group.apps.clone();
            group.entries.retain(|e| {
                !apps
                    .iter()
                    .any(|a| crate::app_identity::same(&a.app_key, &e.app_key))
                    || custom_ui::marker_matches(e)
            });
        }
        let handles = self
            .previews
            .iter()
            .filter(|p| {
                p.parking.is_none()
                    && !self.excluded_apps.contains(&p.chrome.app_key)
                    && p.identity.as_ref().is_some_and(platform::same_window)
                    && self.custom_groups.groups.iter().any(|g| {
                        g.covers(&p.chrome.app_key)
                            && !g.entries.iter().any(|e| {
                                e.matches(p.identity.as_ref().unwrap())
                                    && crate::app_identity::same(&e.app_key, &p.chrome.app_key)
                                    && custom_ui::marker_matches(e)
                            })
                    })
            })
            .map(|p| p.source.handle)
            .collect::<Vec<_>>();
        for handle in handles {
            self.capture_app_window(handle)?;
            let entry = self.custom_entry(handle)?;
            self.custom_groups.include_app_window(entry.clone())?;
            if self.active_custom.is_some_and(|id| {
                self.custom_groups
                    .group(id)
                    .is_ok_and(|g| g.covers(&entry.app_key))
            }) {
                if let Some(p) = self.previews.iter_mut().find(|p| p.source.handle == handle) {
                    p.custom_scope = self.active_custom;
                }
            }
        }
        Ok(())
    }
    pub(super) unsafe fn discover_group_apps(&mut self, id: u64) -> Result<(), String> {
        let rules = self.custom_groups.group(id)?.apps.clone();
        if rules.is_empty() {
            return Ok(());
        }
        for candidate in platform::windows() {
            if self.user_excluded(candidate.handle) {
                continue;
            }
            let path = platform::process_app_key(platform::pid(platform::hwnd(candidate.handle)));
            if !path.as_ref().is_some_and(|path| {
                rules
                    .iter()
                    .any(|a| crate::app_identity::same(&a.app_key, path))
            }) {
                continue;
            }
            if !self
                .previews
                .iter()
                .any(|p| p.source.handle == candidate.handle)
            {
                self.track_visible(candidate)?;
            }
        }
        self.sync_app_memberships()
    }
}
