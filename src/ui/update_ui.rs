//! All update commands converge here; confirmation never holds an App borrow.
use super::*;
impl App {
    pub(super) unsafe fn show_updates(&mut self) -> Result<(), String> {
        if self.update_window.is_none() {
            self.update_window = Some(crate::update_window::Window::new(self.window)?);
        }
        self.sync_updates();
        self.update_window.as_ref().unwrap().show();
        Ok(())
    }
    pub(super) unsafe fn sync_updates(&self) {
        if let Some(w) = &self.update_window {
            w.update(
                &self.updates.status,
                self.updates.busy,
                self.updates.offer.is_some(),
            );
        }
    }
    pub(super) unsafe fn tick_updates(&mut self) {
        if self.benchmark.is_some() {
            return;
        }
        let was_available = self.updates.offer.is_some();
        if self.updates.auto_due(self.automatic_updates) {
            self.updates.check();
        }
        if let Some(prepared) = self.updates.poll() {
            self.pause_enrollment();
            let result = self
                .finish_all()
                .and_then(|_| self.save_preferences_result())
                .and_then(|_| crate::update_install::launch(&prepared, self.session.guard.id()));
            match result {
                Ok(()) => {
                    self.dock.take();
                    self.tracking.pause();
                    DestroyWindow(self.window);
                }
                Err(error) => {
                    self.updates.failed(error);
                    crate::updater::cleanup_directory(&prepared.directory);
                }
            }
        }
        if was_available != self.updates.offer.is_some() {
            if let Some(button) = &self.menu_button {
                button.hint(if self.updates.offer.is_some() {
                    "Update available — open Menu → Updates"
                } else {
                    "Menu"
                });
            }
            self.layout();
        }
        self.sync_updates();
    }
}
pub(super) unsafe fn handle(ptr: *const RefCell<App>, h: HWND, msg: u32, w: WPARAM) -> bool {
    if msg != WM_COMMAND
        || ![UPDATES, UPDATE_CHECK, UPDATE_INSTALL, UPDATE_RELEASES].contains(&(w & 0xffff))
    {
        return false;
    }
    match w & 0xffff {
        UPDATES | UPDATE_CHECK => {
            if let Ok(mut a) = (*ptr).try_borrow_mut() {
                if let Err(error) = a.show_updates() {
                    a.show_error(error);
                }
                if !a.updates.busy {
                    a.updates.check();
                }
                a.sync_updates();
            }
        }
        UPDATE_RELEASES => crate::update_install::releases_link(h),
        UPDATE_INSTALL => {
            let version = {
                let Ok(a) = (*ptr).try_borrow() else {
                    return true;
                };
                if a.updates.busy {
                    return true;
                }
                a.updates
                    .offer
                    .as_ref()
                    .map(|o| o.release.manifest().version.clone())
            };
            let Some(version) = version else {
                return true;
            };
            let text=wide(&format!("Install Stage Manager {version} and restart?\n\nYour managed windows will be restored before updating. Saved preferences and groups are retained.\n\nThis update has a verified project signature, but no Windows publisher signature."));
            if MessageBoxW(
                h,
                text.as_ptr(),
                wide("Install update").as_ptr(),
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            ) == IDYES
            {
                if let Ok(mut a) = (*ptr).try_borrow_mut() {
                    // A reentrant message could have changed the available version.
                    if a.updates.can_install(&version) {
                        a.updates.download();
                    }
                    a.sync_updates();
                }
            }
        }
        _ => {}
    }
    true
}
