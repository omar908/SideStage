//! Appbar recovery is independent of source-window management and group actions.
use super::*;
impl App {
    pub(super) unsafe fn repair_dock(&mut self) -> Result<(), String> {
        if self.fullscreen_pause.paused {
            return Ok(());
        }
        self.dock_check = Instant::now();
        if !self.session.healthy() {
            return Err(
                "Recovery guard intervened; restart SideStage before restoring docking".into(),
            );
        }
        let dock = self
            .dock
            .as_mut()
            .ok_or("Sidebar docking is stopped. Use Resume to reserve desktop space again.")?;
        dock.reregister()?;
        self.place_dock()?;
        self.layout();
        self.notice = "Sidebar desktop reservation restored.".into();
        Ok(())
    }
    pub(super) unsafe fn check_dock(&mut self) {
        if self.dock_check.elapsed().as_secs() < 5
            || self.resizing_sidebar
            || self.fullscreen_pause.paused
            || self.fullscreen_app
            || IsIconic(self.window) != 0
            || self.benchmark.is_some()
        {
            return;
        }
        self.dock_check = Instant::now();
        if self
            .dock
            .as_ref()
            .is_some_and(|dock| !dock.has_reservation())
            && self.session.healthy()
        {
            if let Err(e) = self.repair_dock() {
                self.notice = e;
            }
        }
    }
}
