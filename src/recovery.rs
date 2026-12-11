use crate::{
    model::Journal,
    platform::{self, wide, Handle},
};
use std::os::windows::io::AsRawHandle;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::Threading::*};

pub fn default_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?;
    Ok(PathBuf::from(base)
        .join("StageManagerPrototype")
        .join("recovery.json"))
}

pub fn instance_lock() -> Result<Handle, String> {
    let h = unsafe {
        CreateMutexW(
            std::ptr::null(),
            0,
            wide("Local\\StageManagerPrototype.Instance").as_ptr(),
        )
    };
    if h.is_null() {
        return Err(platform::err("Create single-instance mutex"));
    }
    let lock = Handle(h);
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err(
            "SideStage is already running. Use Restore all or Ctrl+Alt+F12 in that instance."
                .into(),
        );
    }
    Ok(lock)
}

pub fn load(path: &Path) -> Result<Journal, String> {
    match fs::read(path) {
        Ok(bytes) => Journal::decode(&bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Journal::fresh()),
        Err(e) => Err(format!("Read recovery journal: {e}")),
    }
}

pub fn save(path: &Path, journal: &Journal) -> Result<(), String> {
    let parent = path.parent().ok_or("Recovery path has no parent")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec(journal).map_err(|e| e.to_string())?;
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(platform::err("Commit recovery journal"));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestoreIntent {
    Normal,
    Recovery,
}
impl RestoreIntent {
    fn for_guard(explicit_stop: bool) -> Self {
        if explicit_stop {
            Self::Normal
        } else {
            Self::Recovery
        }
    }
}
fn restore_journal(path: &Path, target: Option<u64>, intent: RestoreIntent) -> Result<(), String> {
    let mut journal = load(path)?;
    if journal.windows.is_empty() {
        return Ok(());
    }
    let mut failures = Vec::new();
    journal.windows.retain(|saved| {
        if target.is_some_and(|h| h != saved.hwnd) {
            return true;
        }
        let result = match intent {
            RestoreIntent::Normal => platform::restore_working(saved),
            RestoreIntent::Recovery => platform::restore(saved),
        };
        match result {
            Ok(()) => false,
            Err(e) => {
                failures.push(e);
                true
            }
        }
    });
    save(path, &journal)?;
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}
pub fn recover_file(path: &Path) -> Result<(), String> {
    restore_journal(path, None, RestoreIntent::Recovery)
}

fn event(base: &str, suffix: &str, manual: bool) -> Result<Handle, String> {
    let h = unsafe {
        CreateEventW(
            std::ptr::null(),
            manual.into(),
            0,
            wide(&format!("Local\\{base}.{suffix}")).as_ptr(),
        )
    };
    if h.is_null() {
        Err(platform::err("Create recovery event"))
    } else {
        Ok(Handle(h))
    }
}
fn open_event(base: &str, suffix: &str) -> Result<Handle, String> {
    let h = unsafe {
        OpenEventW(
            SYNCHRONIZE | EVENT_MODIFY_STATE,
            0,
            wide(&format!("Local\\{base}.{suffix}")).as_ptr(),
        )
    };
    if h.is_null() {
        Err(platform::err("Open recovery event"))
    } else {
        Ok(Handle(h))
    }
}

struct PendingActivation {
    identity: crate::model::SavedWindow,
    started: std::time::Instant,
    progress: crate::activation_bounds::Progress,
    first_observation: Option<String>,
}

pub struct Session {
    pub path: PathBuf,
    property: String,
    heartbeat: Handle,
    recovered: Handle,
    stop: Handle,
    pub guard: Child,
    activations: std::collections::HashMap<u64, PendingActivation>,
    pub activation_report: String,
}

impl Session {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        let pid = unsafe { GetCurrentProcessId() };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let property = format!("StageManagerPrototype.{pid}.{stamp}");
        let heartbeat = event(&property, "heartbeat", false)?;
        let recovered = event(&property, "recovered", true)?;
        let stop = event(&property, "stop", true)?;
        let ready = event(&property, "ready", false)?;
        let mut guard = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg("--guard")
            .arg(pid.to_string())
            .arg(&property)
            .arg(&path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Start recovery guard: {e}"))?;
        if unsafe { WaitForSingleObject(ready.0, 5000) } != WAIT_OBJECT_0 {
            let _ = guard.kill();
            let _ = guard.wait();
            return Err("Recovery guard did not become ready; no windows were moved".into());
        }
        Ok(Self {
            path,
            property,
            heartbeat,
            recovered,
            stop,
            guard,
            activations: Default::default(),
            activation_report: "No maximized activation checked yet".into(),
        })
    }
    pub fn pulse(&self) {
        unsafe {
            SetEvent(self.heartbeat.0);
        }
    }
    pub fn healthy(&mut self) -> bool {
        (unsafe { WaitForSingleObject(self.recovered.0, 0) != WAIT_OBJECT_0 })
            && matches!(self.guard.try_wait(), Ok(None))
    }
    pub fn track(&mut self, h: HWND) -> Result<(), String> {
        self.apply_with_baseline(h, 0, false, None)
    }
    pub fn apply(&mut self, h: HWND, mode: usize) -> Result<(), String> {
        self.apply_with_baseline(h, mode, false, None)
    }
    pub fn begin_minimized_parking(
        &mut self,
        h: HWND,
        observed: Option<&crate::geometry::Observation>,
    ) -> Result<(), String> {
        self.apply_with_baseline(h, 1, true, observed)
    }
    fn apply_with_baseline(
        &mut self,
        h: HWND,
        mode: usize,
        from_minimize: bool,
        observed: Option<&crate::geometry::Observation>,
    ) -> Result<(), String> {
        if !self.healthy() {
            return Err("Recovery guard intervened or stopped. Restart the prototype before moving windows.".into());
        }
        self.pulse();
        let mut journal = load(&self.path)?;
        // Discard stale records before assigning this session marker to a recycled HWND.
        journal.windows.retain(platform::same_window);
        if !journal
            .windows
            .iter()
            .any(|w| w.hwnd == h as u64 && platform::same_window(w))
        {
            if let Some(reason) = platform::exclusion_reason(h) {
                return Err(format!("Window excluded from enrollment: {reason}"));
            }
            if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(h) } == 0 {
                return Err("Select a visible window first".into());
            }
            if journal.windows.len() >= crate::model::MAX_MANAGED {
                return Err("Sidebar capacity reached; window left alone".into());
            }
            let mut saved = platform::snapshot(h, &self.property)?;
            if from_minimize {
                if let Some(o) = observed {
                    o.apply_to(&mut saved);
                }
                crate::model::before_minimize(&mut saved);
            }
            journal.windows.push(saved.clone());
            if let Err(e) = save(&self.path, &journal) {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::RemovePropW(
                        h,
                        wide(&saved.property).as_ptr(),
                    );
                }
                return Err(format!("No window moved: {e}"));
            }
        }
        if !self.healthy() {
            return Err("Guard intervened during journal write; no placement applied".into());
        }
        self.pulse();
        if mode == 0 {
            return Ok(());
        }
        if from_minimize {
            platform::normalize_for_parking(h)
        } else {
            platform::change(h, mode)
        }
    }
    pub fn park_with_layout(
        &mut self,
        h: HWND,
        latest: Option<&crate::model::SavedWindow>,
    ) -> Result<crate::parking::Target, String> {
        self.activations.remove(&(h as usize as u64));
        self.apply_with_baseline(h, 0, false, None)?;
        let original = self.managed(h as usize as u64)?;
        let desired = crate::model::working_placement(&original, latest)?;
        self.pulse();
        platform::park_at_size(h, desired.frame)
    }
    pub fn correct_parking(
        &mut self,
        handle: u64,
        target: crate::parking::Target,
    ) -> Result<(), String> {
        if !self.healthy() {
            return Err("Recovery guard unavailable; parking correction cancelled".into());
        }
        self.managed(handle)?;
        self.pulse();
        platform::correct_parking(platform::hwnd(handle), target)
    }
    pub fn managed(&self, target: u64) -> Result<crate::model::SavedWindow, String> {
        let saved = load(&self.path)?
            .windows
            .into_iter()
            .find(|w| w.hwnd == target)
            .ok_or("Window is no longer managed; remove and add it again")?;
        if !platform::same_window(&saved) {
            return Err("Managed source closed or changed identity".into());
        }
        if platform::app_hidden(platform::hwnd(target)) {
            return Err("The app hid this window. Reopen it from the app or its tray icon.".into());
        }
        Ok(saved)
    }
    pub fn show(
        &mut self,
        target: u64,
        latest: Option<&crate::model::SavedWindow>,
    ) -> Result<(), String> {
        if !self.healthy() {
            return Err("Recovery guard unavailable; use Restore all and restart".into());
        }
        let original = self.managed(target)?;
        let mut saved = crate::model::working_placement(&original, latest)?;
        // Activation opens an originally minimized source while final recovery
        // still uses its untouched original show state from the journal.
        crate::model::before_minimize(&mut saved);
        self.pulse();
        platform::reveal_for_activation(&saved)?;
        self.activations.remove(&target);
        if saved.show == windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWMAXIMIZED as u32 {
            self.queue_activation(original);
        }
        Ok(())
    }
    pub fn focus(&mut self, target: u64) -> Result<(), String> {
        if !self.healthy() {
            return Err("Recovery guard unavailable".into());
        }
        let identity = self.managed(target)?;
        if !self.activations.contains_key(&target)
            && unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::IsZoomed(platform::hwnd(target))
            } != 0
        {
            self.queue_activation(identity);
        }
        platform::refresh_maximized(platform::hwnd(target))?;
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            let h = platform::hwnd(target);
            if IsIconic(h) != 0 {
                ShowWindowAsync(h, SW_RESTORE);
            } else if IsWindowVisible(h) == 0 {
                ShowWindowAsync(h, SW_SHOWNA);
            }
        }
        // Windows can deny foreground activation; report it rather than claiming success.
        if unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(platform::hwnd(target))
        } == 0
        {
            return Err("Window restored, but Windows denied foreground focus".into());
        }
        Ok(())
    }
    fn queue_activation(&mut self, identity: crate::model::SavedWindow) {
        self.activation_report = format!("Activation {} queued", identity.hwnd);
        self.activations.insert(
            identity.hwnd,
            PendingActivation {
                identity,
                started: std::time::Instant::now(),
                progress: Default::default(),
                first_observation: None,
            },
        );
    }
    pub fn has_activation_checks(&self) -> bool {
        !self.activations.is_empty()
    }
    pub fn cancel_activation_checks(&mut self) {
        self.activations.clear();
    }
    pub fn poll_activation_checks(&mut self, presented: &[u64]) -> Result<(), String> {
        if !self.healthy() {
            self.activations.clear();
            return Ok(());
        }
        let pending = std::mem::take(&mut self.activations);
        let mut errors = Vec::new();
        for (handle, mut task) in pending {
            if !presented.contains(&handle) || !platform::same_window(&task.identity) {
                continue;
            }
            let result = (|| {
                let observation = platform::activation_observation(platform::hwnd(handle))?;
                let sample = observation.details;
                let first = task.first_observation.get_or_insert_with(|| sample.clone());
                let step = task.progress.poll(
                    task.started.elapsed(),
                    observation.maximized,
                    observation.interacting,
                    observation.correction,
                );
                self.activation_report =
                    format!("Activation {handle}: {step:?}; first: {first}; latest: {sample}");
                match step {
                    crate::activation_bounds::Step::Wait => Ok(false),
                    crate::activation_bounds::Step::Correct(target) => {
                        // Revalidate immediately before the bounded native mutation.
                        if !self.healthy() || !platform::same_window(&task.identity) { return Ok(true); }
                        self.pulse();
                        platform::fit_activated_maximized(platform::hwnd(handle), target)?;
                        Ok(false)
                    }
                    crate::activation_bounds::Step::Timeout => Err(
                        format!("Maximized window did not settle within the activation bounds check: {sample}")),
                    _ => Ok(true),
                }
            })();
            match result {
                Ok(false) => {
                    self.activations.insert(handle, task);
                }
                Ok(true) => {}
                Err(error) => {
                    self.activation_report = error.clone();
                    errors.push(error);
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    /// Normal unmanagement uses working geometry; the on-disk recovery baseline
    /// remains untouched until restoration succeeds and its entry is retired.
    pub fn finish(
        &mut self,
        target: u64,
        latest: Option<&crate::model::SavedWindow>,
    ) -> Result<(), String> {
        self.activations.remove(&target);
        if unsafe { WaitForSingleObject(self.recovered.0, 0) } == WAIT_OBJECT_0 {
            // Let the guard finish with the original baseline; never race its restore.
            return self.restore(Some(target));
        }
        self.pulse();
        let mut journal = load(&self.path)?;
        if let Some(original) = journal.windows.iter().find(|w| w.hwnd == target) {
            if platform::same_window(original) {
                let working = crate::model::working_placement(original, latest)?;
                platform::restore_working(&platform::resolved_layout(&working))?;
            }
            journal.windows.retain(|w| w.hwnd != target);
            save(&self.path, &journal)?;
        }
        Ok(())
    }
    pub fn restore(&mut self, target: Option<u64>) -> Result<(), String> {
        self.activations
            .retain(|handle, _| target.is_some_and(|t| t != *handle));
        if unsafe { WaitForSingleObject(self.recovered.0, 0) } == WAIT_OBJECT_0
            && unsafe { WaitForSingleObject(self.guard.as_raw_handle() as HANDLE, 2000) }
                != WAIT_OBJECT_0
        {
            return Err("Guard recovery is still in progress; retry shortly".into());
        }
        let intervened = unsafe { WaitForSingleObject(self.recovered.0, 0) } == WAIT_OBJECT_0;
        restore_journal(
            &self.path,
            target,
            if intervened {
                RestoreIntent::Recovery
            } else {
                RestoreIntent::Normal
            },
        )
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Err(e) = self.restore(None) {
            eprintln!("Recovery remains pending: {e}");
        }
        unsafe {
            SetEvent(self.stop.0);
        }
        // Let final recovery finish before releasing the primary instance lock.
        unsafe {
            WaitForSingleObject(self.guard.as_raw_handle() as HANDLE, 3000);
        }
    }
}

pub fn guard(args: &[String]) -> Result<(), String> {
    if args.len() != 3 {
        return Err("Invalid guard arguments".into());
    }
    platform::enable_dpi();
    // Keep the instance object alive until recovery finishes, including after parent death.
    let lock = unsafe {
        CreateMutexW(
            std::ptr::null(),
            0,
            wide("Local\\StageManagerPrototype.Instance").as_ptr(),
        )
    };
    if lock.is_null() {
        return Err(platform::err("Hold recovery instance lock"));
    }
    let _lock = Handle(lock);
    let pid = args[0].parse::<u32>().map_err(|e| e.to_string())?;
    let parent = platform::process(pid)?;
    let beat = open_event(&args[1], "heartbeat")?;
    let recovered = open_event(&args[1], "recovered")?;
    let stop = open_event(&args[1], "stop")?;
    let ready = open_event(&args[1], "ready")?;
    let path = Path::new(&args[2]);
    let mut watchdog = crate::watchdog::Watchdog::new(crate::system_clock::awake_time()?);
    unsafe {
        SetEvent(ready.0);
    }
    let handles = [parent.0, beat.0, stop.0];
    loop {
        let wait =
            unsafe { WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, 1000) };
        let event = if wait == WAIT_OBJECT_0 {
            crate::watchdog::Event::ParentExited
        } else if wait == WAIT_OBJECT_0 + 1 {
            crate::watchdog::Event::Heartbeat
        } else if wait == WAIT_OBJECT_0 + 2 {
            crate::watchdog::Event::Stop
        } else if wait == WAIT_TIMEOUT {
            crate::watchdog::Event::Poll
        } else {
            crate::watchdog::Event::Fault
        };
        if watchdog.observe(event, crate::system_clock::awake_time().ok())
            == crate::watchdog::Decision::Recover
        {
            unsafe {
                SetEvent(recovered.0);
            }
            // An explicit normal stop is not a crash, including when parent exit
            // and stop become signaled together. All normal cleanup respects tray hiding.
            let explicit_stop = unsafe { WaitForSingleObject(stop.0, 0) } == WAIT_OBJECT_0;
            let result = restore_journal(path, None, RestoreIntent::for_guard(explicit_stop));
            // A marker without window names gives the smoke test an observable completion signal.
            if let Some(dir) = path.parent() {
                let _ = File::create(dir.join("guard-finished"));
            }
            return result;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journal_atomic_replace_and_corruption_are_handled() {
        let dir = std::env::temp_dir().join(format!("stage-journal-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("recovery.json");
        assert!(load(&path).unwrap().windows.is_empty());
        save(&path, &Journal::fresh()).unwrap();
        save(&path, &Journal::fresh()).unwrap();
        assert_eq!(load(&path).unwrap().version, 1);
        fs::write(&path, b"not json").unwrap();
        assert!(recover_file(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"not json");
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

#[cfg(test)]
mod normal_exit_tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    #[test]
    fn session_fallback_and_guard_normal_stop_keep_hidden_sources_hidden_and_retire_journal() {
        for intent in [RestoreIntent::Normal, RestoreIntent::for_guard(true)] {
            unsafe {
                let h = CreateWindowExW(
                    0,
                    wide("STATIC").as_ptr(),
                    std::ptr::null(),
                    WS_OVERLAPPEDWINDOW,
                    60,
                    60,
                    400,
                    250,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                assert!(!h.is_null());
                let mut saved =
                    platform::snapshot(h, "StageManagerPrototype.NormalExitFixture").unwrap();
                saved.show = SW_SHOWNORMAL as u32;
                let dir = std::env::temp_dir().join(format!(
                    "sidestage-exit-test-{}-{}",
                    std::process::id(),
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_nanos()
                ));
                fs::create_dir_all(&dir).unwrap();
                let path = dir.join("recovery.json");
                let mut journal = Journal::fresh();
                journal.windows.push(saved.clone());
                save(&path, &journal).unwrap();
                restore_journal(&path, None, intent).unwrap();
                assert_eq!(IsWindowVisible(h), 0);
                assert!(load(&path).unwrap().windows.is_empty());
                assert!(!platform::same_window(&saved));
                // A final guard pass must be harmless after the UI retired the source.
                restore_journal(&path, None, RestoreIntent::for_guard(true)).unwrap();
                assert_eq!(IsWindowVisible(h), 0);
                assert_eq!(RestoreIntent::for_guard(false), RestoreIntent::Recovery);
                DestroyWindow(h);
                fs::remove_file(&path).unwrap();
                fs::remove_dir(&dir).unwrap();
            }
        }
    }
}
