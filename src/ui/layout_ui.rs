//! Dock reflow uses the same relative layout resolver as managed activation.
use super::*;
use crate::model::SavedWindow;
impl App {
    pub(super) unsafe fn prepare_layout_reflow(&mut self, monitor: HMONITOR) -> Vec<SavedWindow> {
        if self.dock.is_none() || !self.session.healthy() {
            return vec![];
        }
        // Upgrade old preference snapshots before the work area changes.
        for entry in self
            .custom_groups
            .groups
            .iter_mut()
            .flat_map(|g| &mut g.entries)
            .chain(&mut self.custom_groups.app_layouts)
        {
            if entry.layout.region.is_none() {
                entry.layout.region = platform::infer_saved_region(&entry.layout, monitor);
            }
        }
        let mut shown = Vec::new();
        for p in self.previews.iter_mut().filter(|p| p.parking.is_none()) {
            let Some(identity) = &p.identity else {
                continue;
            };
            if !platform::same_window(identity) {
                continue;
            }
            let source = platform::hwnd(p.source.handle);
            if platform::app_hidden(source) {
                continue;
            }
            let mut layout = if p.presented
                && IsIconic(source) == 0
                && MonitorFromWindow(source, MONITOR_DEFAULTTONEAREST) == monitor
            {
                match platform::working_snapshot(
                    source,
                    &identity.property,
                    p.latest_placement.as_ref(),
                ) {
                    Ok(saved) => saved,
                    Err(_) => continue,
                }
            } else {
                p.latest_placement
                    .clone()
                    .unwrap_or_else(|| identity.clone())
            };
            if layout.region.is_none() {
                layout.region = platform::infer_saved_region(&layout, monitor);
            }
            if p.presented
                && IsIconic(source) == 0
                && MonitorFromWindow(source, MONITOR_DEFAULTTONEAREST) == monitor
            {
                shown.push(layout.clone());
            }
            p.latest_placement = Some(layout);
        }
        shown
    }
    pub(super) unsafe fn reflow_layouts(
        &mut self,
        layouts: Vec<SavedWindow>,
        before: [i32; 4],
        after: [i32; 4],
    ) {
        if !self.session.healthy() {
            return;
        }
        for layout in layouts {
            if layout.region.is_none() && layout.show != SW_SHOWMAXIMIZED as u32 {
                continue;
            }
            match platform::reflow_shown(&layout, before, after) {
                Ok(resolved) => {
                    if let Some(p) = self
                        .previews
                        .iter_mut()
                        .find(|p| p.source.handle == layout.hwnd)
                    {
                        p.latest_placement = Some(resolved);
                    }
                }
                Err(error) => self.notice = error,
            }
            self.session.pulse();
        }
    }
}
