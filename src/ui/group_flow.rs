//! Direct group gestures and independent app placement ownership.
use super::*;
use crate::custom_groups::{self, Entry};
impl App {
    pub(super) fn adopt_app_layout(&mut self, handle: u64) {
        let preserved = self
            .previews
            .iter()
            .find(|p| p.source.handle == handle)
            .and_then(|p| p.identity.as_ref())
            .and_then(|identity| self.custom_groups.app_entry(identity))
            .is_some_and(|e| unsafe { custom_ui::marker_matches(e) });
        if preserved {
            if let Some(p) = self.previews.iter_mut().find(|p| p.source.handle == handle) {
                p.custom_scope = Some(0);
            }
        }
    }
    pub(super) unsafe fn capture_app_window(&mut self, handle: u64) -> Result<(), String> {
        if !self
            .previews
            .iter()
            .any(|p| p.source.handle == handle && p.custom_scope.is_none() && p.parking.is_none())
        {
            return Ok(());
        }
        let entry = self.custom_entry(handle)?;
        if self.custom_groups.app_layouts.len() >= crate::model::MAX_MANAGED {
            self.custom_groups
                .app_layouts
                .retain(|e| custom_ui::marker_matches(e));
        }
        self.custom_groups.remember_app(entry);
        Ok(())
    }
    pub(super) unsafe fn adopt_active_members(&mut self, id: u64) -> Result<(), String> {
        if self.active_custom != Some(id) {
            return Ok(());
        }
        let handles = self
            .custom_groups
            .group(id)?
            .entries
            .iter()
            .filter(|e| {
                custom_ui::marker_matches(e)
                    && self.previews.iter().any(|p| {
                        p.source.handle == e.layout.hwnd
                            && p.presented
                            && p.identity.as_ref().is_some_and(|w| e.matches(w))
                    })
            })
            .map(|e| e.layout.hwnd)
            .collect::<Vec<_>>();
        for h in handles {
            self.capture_app_window(h)?;
            if let Some(p) = self.previews.iter_mut().find(|p| p.source.handle == h) {
                p.custom_scope = Some(id);
            }
        }
        Ok(())
    }
    pub(super) unsafe fn capture_app_layouts(&mut self) -> Result<(), String> {
        self.custom_groups
            .app_layouts
            .retain(|e| custom_ui::marker_matches(e));
        let handles = self
            .previews
            .iter()
            .filter(|p| {
                p.custom_scope.is_none()
                    && p.parking.is_none()
                    && p.identity.as_ref().is_some_and(platform::same_window)
            })
            .map(|p| p.source.handle)
            .collect::<Vec<_>>();
        for h in handles {
            self.capture_app_window(h)?;
        }
        self.save_preferences();
        Ok(())
    }
    pub(super) unsafe fn app_entry(&self, handle: u64) -> Option<Entry> {
        let original = self
            .previews
            .iter()
            .find(|p| p.source.handle == handle)?
            .identity
            .as_ref()?;
        self.custom_groups
            .app_entry(original)
            .filter(|e| custom_ui::marker_matches(e))
            .cloned()
    }
    pub(super) unsafe fn apply_entry(
        &mut self,
        handle: u64,
        entry: &Entry,
        scope: Option<u64>,
    ) -> Result<(), String> {
        self.require_allowed(handle)?;
        let original = self.session.managed(handle)?;
        if !custom_ui::marker_matches(entry) {
            return Err("Window layout identity is no longer valid".into());
        }
        let placement = custom_groups::visible_placement(
            entry.placement(&original)?,
            &self
                .monitors
                .iter()
                .map(|m| [m.area.left, m.area.top, m.area.right, m.area.bottom])
                .collect::<Vec<_>>(),
        );
        self.session.show(handle, Some(&placement))?;
        let p = self
            .previews
            .iter_mut()
            .find(|p| p.source.handle == handle)
            .ok_or("Window no longer managed")?;
        p.latest_placement = Some(placement);
        p.custom_scope = scope;
        p.parking = None;
        Ok(())
    }
    pub(super) unsafe fn restore_app_window(&mut self, handle: u64) -> Result<(), String> {
        if let Some(entry) = self.app_entry(handle) {
            self.apply_entry(handle, &entry, None)?;
        } else {
            self.capture_app_window(handle)?;
        }
        Ok(())
    }
    pub(super) unsafe fn open_window_gesture(
        &mut self,
        handle: u64,
        source_group: Option<u64>,
    ) -> Result<(), String> {
        self.cancel_peek();
        self.require_allowed(handle)?;
        self.session.managed(handle)?;
        self.capture_app_window(handle)?;
        let active = self
            .active_custom
            .filter(|id| self.custom_groups.group(*id).is_ok());
        let existing_active = active.is_some_and(|id| {
            self.custom_groups.group(id).is_ok_and(|g| {
                g.entries
                    .iter()
                    .any(|e| e.layout.hwnd == handle && custom_ui::marker_matches(e))
            })
        });
        let entry = if existing_active {
            self.custom_entry(handle)?
        } else if let Some(id) = source_group {
            self.custom_groups
                .group(id)?
                .entries
                .iter()
                .find(|e| e.layout.hwnd == handle)
                .cloned()
                .ok_or("Window is not in this group")?
        } else {
            if let Some(entry) = self.app_entry(handle) {
                entry
            } else {
                self.custom_entry(handle)?
            }
        };
        if let Some(id) = active {
            // A member click joins the current workspace; headers remain stage switches.
            let mut updated = self.custom_groups.clone();
            updated.add(id, entry.clone())?;
            self.apply_entry(handle, &entry, Some(id))?;
            self.show_one(handle)?;
            self.custom_groups = updated;
            self.active_app = Some(custom_groups::key(id));
            self.foreground_history.used(&custom_groups::key(id));
            self.save_preferences();
            self.notice =
                "Window added to the active group. Minimize to remove it from this group.".into();
        } else {
            self.apply_entry(handle, &entry, source_group)?;
            self.show_one(handle)?;
            self.save_preferences();
        }
        Ok(())
    }
    pub(super) unsafe fn remove_minimized_membership(&mut self, handle: u64) {
        if let Some(id) = self.minimize_groups.remove(&handle) {
            if self.custom_groups.group(id).is_ok_and(|g| {
                g.entries
                    .iter()
                    .any(|e| e.layout.hwnd == handle && custom_ui::marker_matches(e))
            }) {
                let rule_member = self
                    .previews
                    .iter()
                    .find(|p| p.source.handle == handle)
                    .is_some_and(|p| {
                        self.custom_groups
                            .group(id)
                            .is_ok_and(|g| !g.remove_on_minimize(&p.chrome.app_key))
                    });
                if !rule_member {
                    self.custom_groups.remove(id, handle);
                }
                self.save_preferences();
            }
        }
    }
}
