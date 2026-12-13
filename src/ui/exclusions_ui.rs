//! Exclusion actions run outside App borrows during modal native prompts.
use super::*;
impl App {
    pub(super) unsafe fn user_excluded(&self, handle: u64) -> bool {
        if self.excluded_apps.0.is_empty() {
            return false;
        }
        self.previews
            .iter()
            .find(|p| p.source.handle == handle)
            .is_some_and(|p| self.excluded_apps.contains(&p.chrome.app_key))
            || platform::process_app_key(platform::pid(platform::hwnd(handle)))
                .is_some_and(|path| self.excluded_apps.contains(&path))
    }
    pub(super) unsafe fn require_allowed(&self, handle: u64) -> Result<(), String> {
        if self.user_excluded(handle) {
            Err(crate::app_exclusions::BLOCKED.into())
        } else {
            Ok(())
        }
    }
    pub(super) unsafe fn has_collectible_windows(&self) -> bool {
        platform::windows()
            .iter()
            .any(|c| !self.user_excluded(c.handle) && IsIconic(platform::hwnd(c.handle)) == 0)
    }
    pub(super) unsafe fn allowed_candidate(&self, h: HWND) -> Option<Candidate> {
        if self.user_excluded(h as u64) {
            None
        } else {
            platform::candidate(h)
        }
    }
    unsafe fn exclude_app(&mut self, entry: crate::app_exclusions::Entry) -> Result<(), String> {
        self.cancel_peek();
        self.cancel_foreground_retry();
        self.cancel_startup_collection();
        // Save the active group's latest arrangement, leaving other groups untouched.
        let active = self.active_custom;
        self.leave_custom(None)?;
        self.active_custom = active;
        self.remember_presented()?;
        let previous = self.excluded_apps.clone();
        self.excluded_apps.add(entry.clone())?;
        if let Err(error) = self.save_preferences_result() {
            self.excluded_apps = previous;
            return Err(error);
        }
        let handles = self
            .previews
            .iter()
            .filter(|p| entry.matches(&p.chrome.app_key))
            .map(|p| p.source.handle)
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        // Restore through normal recovery cleanup, but preserve saved custom memberships.
        for handle in handles {
            self.pending_minimize.retain(|p| p.0 != handle);
            self.minimize_groups.remove(&handle);
            self.parking_checks.remove(&handle);
            let Some(index) = self.previews.iter().position(|p| p.source.handle == handle) else {
                continue;
            };
            self.previews[index].parking = None;
            self.previews[index].state = "Recovery needed".into();
            let session = &mut self.session;
            self.selected = index;
            if let Err(error) =
                crate::model::remove_preview(&mut self.previews, &mut self.selected, |p| {
                    session.finish(p.source.handle, p.latest_placement.as_ref())
                })
            {
                errors.push(error); // Keep the managed preview and recovery journal on failure.
                continue;
            }
            self.groups.unassign(handle);
            if self.active == Some(handle) {
                self.active = None;
            }
        }
        if self
            .active_app
            .as_ref()
            .is_some_and(|key| self.excluded_apps.contains(key))
        {
            self.active_app = None;
        }
        self.save_preferences_result()?;
        self.sync_settings();
        self.layout();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!("App excluded, but some windows could not be restored. Use Restore all or allow the app again to retry: {}", errors.join("; ")))
        }
    }
    unsafe fn allow_apps(&mut self, paths: &[String]) -> Result<(), String> {
        let old = self.excluded_apps.clone();
        self.excluded_apps.allow(paths);
        if let Err(error) = self.save_preferences_result() {
            self.excluded_apps = old;
            return Err(error);
        }
        self.notice =
            "Selected apps are allowed again. They can be enrolled on their next interaction."
                .into();
        self.sync_settings();
        if let Some(window) = &self.settings_window {
            window.action_feedback(&self.notice);
        }
        self.layout();
        Ok(())
    }
}
pub(super) unsafe fn handle(
    ptr: *const RefCell<App>,
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> bool {
    let command =
        msg == WM_COMMAND && w & 0xffff == EXCLUDED_APPS && (w >> 16) as u32 == BN_CLICKED;
    if !command && msg != crate::spatial::EXCLUDE_APP_MESSAGE {
        return false;
    }
    let busy = (*ptr).try_borrow_mut().is_err();
    if busy {
        PostMessageW(h, msg, w, l);
        return true;
    }
    if command {
        manage(ptr, h);
        return true;
    }
    if msg != crate::spatial::EXCLUDE_APP_MESSAGE {
        return false;
    }
    let result = exclude(ptr, h, w as u64, l as u64);
    if let Err(error) = result {
        report(h, &error);
    }
    true
}
unsafe fn report(h: HWND, text: &str) {
    MessageBoxW(
        h,
        wide(text).as_ptr(),
        wide("Excluded apps").as_ptr(),
        MB_OK | MB_ICONWARNING,
    );
}
unsafe fn exclude(
    ptr: *const RefCell<App>,
    h: HWND,
    handle: u64,
    token: u64,
) -> Result<(), String> {
    let entry = {
        let app = (*ptr).borrow();
        let p = app
            .previews
            .iter()
            .find(|p| p.source.handle == handle && p.chrome.token == token)
            .ok_or("This window is no longer managed")?;
        app.session.managed(handle)?;
        crate::app_exclusions::Entry {
            name: p.chrome.app_name.clone(),
            path: p.chrome.app_key.clone(),
        }
    };
    let mut validation = crate::app_exclusions::Book::default();
    validation.add(entry.clone())?;
    let text = format!("Exclude {} from SideStage?\n\n{}\n\nAll managed windows of this app will be restored and left alone, including future windows. Saved group slots keep their layouts but cannot open this app.\n\nYou can allow it again in Settings → Advanced → Excluded apps.",entry.name,entry.path);
    if MessageBoxW(
        h,
        wide(&text).as_ptr(),
        wide("Exclude app").as_ptr(),
        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
    ) != IDYES
    {
        return Ok(());
    }
    let mut app = (*ptr).borrow_mut();
    if !app.previews.iter().any(|p| {
        p.source.handle == handle && p.chrome.token == token && p.chrome.app_key == entry.path
    }) {
        return Err("The selected window changed while confirming; reopen its menu.".into());
    }
    app.session.managed(handle)?;
    app.exclude_app(entry)?;
    app.notice = "App excluded. Its windows remain open; saved group layouts are preserved.".into();
    Ok(())
}
unsafe fn manage(ptr: *const RefCell<App>, owner: HWND) {
    let entries = (*ptr).borrow().excluded_apps.0.clone();
    if entries.is_empty() {
        MessageBoxW(owner,wide("No apps are excluded. To add one, right-click a window in its flyout and choose Exclude this app. Built-in Windows exclusions are managed separately.").as_ptr(),wide("Excluded apps").as_ptr(),MB_OK|MB_ICONINFORMATION);
        return;
    }
    let labels = entries
        .iter()
        .map(|e| format!("{} — {}", e.name, e.path))
        .collect::<Vec<_>>();
    let empty = [];
    let result = crate::dialogs::labelled_prompt(owner,"Excluded apps","User exclusions",Some(&labels),crate::dialogs::PromptLabels {
        field:"Apps",hint:Some("Select apps to allow again, then click Allow selected apps. They will stay where they are until their next enrollment. Rules match executable paths. Built-in Windows exclusions remain protected."),
        confirm:"Allow selected apps",readonly:true,selected:Some(&empty),allow_empty:true
    },None);
    match result {
        Ok(Some(answer)) => {
            let paths = answer
                .selected
                .into_iter()
                .filter_map(|i| entries.get(i).map(|e| e.path.clone()))
                .collect::<Vec<_>>();
            let result = (*ptr).borrow_mut().allow_apps(&paths);
            if let Err(error) = result {
                report(owner, &error);
            }
        }
        Ok(None) => {}
        Err(error) => report(owner, &error),
    }
}
