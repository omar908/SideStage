//! HTTPS transport and disposable staging. No UI, source-window actions, or installer execution.
use serde::{Deserialize, Serialize};
use stage_manager_prototype::update_protocol as protocol;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES: &str = "https://github.com/omar908/stage-manager-prototype/releases";
#[derive(Clone, Debug)]
pub struct Offer {
    pub release: protocol::VerifiedRelease,
    pub manifest: Vec<u8>,
    pub signature: Vec<u8>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub schema: u32,
    pub manifest: Vec<u8>,
    pub signature: Vec<u8>,
    pub destination: PathBuf,
    pub original_sha256: String,
    pub parent: u32,
    pub guard: u32,
}
pub struct Prepared {
    pub directory: PathBuf,
    pub destination: PathBuf,
    pub original_sha256: String,
    pub offer: Offer,
}
pub enum Event {
    Checked(Result<Option<Offer>, String>),
    Prepared(Result<Prepared, String>),
}
pub struct Controller {
    pub offer: Option<Offer>,
    pub status: String,
    pub busy: bool,
    receiver: Option<mpsc::Receiver<Event>>,
    next: Instant,
}
impl Default for Controller {
    fn default() -> Self {
        Self{offer:None,status:format!("Version {CURRENT}. Updates are checked over HTTPS; installation always asks first."),busy:false,receiver:None,next:Instant::now()+Duration::from_secs(5)}
    }
}
impl Controller {
    pub fn auto_due(&self, enabled: bool) -> bool {
        enabled && !self.busy && Instant::now() >= self.next
    }
    pub fn check(&mut self) {
        self.start_check_with(|| {
            cleanup_stale();
            check()
        });
    }
    fn start_check_with(
        &mut self,
        task: impl FnOnce() -> Result<Option<Offer>, String> + Send + 'static,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = "Checking for updates…".into();
        self.next = Instant::now() + Duration::from_secs(6 * 60 * 60);
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(Event::Checked(task()));
        });
    }
    pub fn can_install(&self, version: &str) -> bool {
        !self.busy
            && self
                .offer
                .as_ref()
                .is_some_and(|o| o.release.manifest().version == version)
    }
    pub fn download(&mut self) {
        if self.busy {
            return;
        }
        let Some(offer) = self.offer.clone() else {
            return;
        };
        self.busy = true;
        self.status = "Downloading and verifying the update…".into();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(Event::Prepared(prepare(offer)));
        });
    }
    pub fn poll(&mut self) -> Option<Prepared> {
        let event = match self.receiver.as_ref()?.try_recv() {
            Ok(event) => event,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => {
                self.busy = false;
                self.receiver = None;
                self.status = "Update worker stopped. Check again to retry.".into();
                return None;
            }
        };
        self.receiver = None;
        self.busy = false;
        match event {
            Event::Checked(Ok(offer)) => {
                self.status = if let Some(o) = &offer {
                    format!("Version {} is available. Installing restores managed windows and restarts Stage Manager.",o.release.manifest().version)
                } else {
                    format!("You're up to date (checked {}).", checked_at())
                };
                self.offer = offer;
            }
            Event::Checked(Err(e)) => {
                self.offer = None;
                self.status = format!(
                    "Could not check for updates: {e}. You can retry or open GitHub releases."
                );
            }
            Event::Prepared(Ok(p)) => {
                self.busy = true;
                self.status = "Verified. Restoring windows before restart…".into();
                return Some(p);
            }
            Event::Prepared(Err(e)) => {
                self.status =
                    format!("Update was not installed: {e}. Retry Install or open GitHub releases.")
            }
        }
        None
    }
    pub fn failed(&mut self, error: String) {
        self.busy = false;
        self.status = format!("Update postponed: {error}. Nothing was replaced.");
    }
}
fn checked_at() -> String {
    unsafe {
        let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
    }
}
fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .https_only(true)
            .timeout_global(Some(Duration::from_secs(seconds)))
            .timeout_connect(Some(Duration::from_secs(15)))
            .max_redirects(5)
            .build(),
    )
}
fn metadata(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let mut response = agent(30)
        .get(url)
        .header(
            "User-Agent",
            concat!("StageManager/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| {
            if matches!(e, ureq::Error::StatusCode(404)) {
                "No signed update feed is published yet".into()
            } else {
                format!("Network request failed: {e}")
            }
        })?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("Update metadata exceeds its size limit".into());
    }
    Ok(bytes)
}
pub fn check() -> Result<Option<Offer>, String> {
    let base = format!(
        "https://github.com/{}/releases/latest/download",
        protocol::REPOSITORY
    );
    let bytes = metadata(&format!("{base}/update.json"), protocol::MAX_MANIFEST)?;
    let signature = metadata(&format!("{base}/update.json.sig"), 1024)?;
    let key = protocol::public_key(include_str!("../release/update-public-key.txt"))?;
    Ok(
        protocol::verify_manifest(&bytes, &signature, &key, CURRENT)?.map(|release| Offer {
            release,
            manifest: bytes,
            signature,
        }),
    )
}
fn updates_root() -> Result<PathBuf, String> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?)
            .join("StageManagerPrototype")
            .join("updates"),
    )
}
fn prepare(offer: Offer) -> Result<Prepared, String> {
    let root = updates_root()?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let dir = root.join(format!("update-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        let destination = std::env::current_exe().map_err(|e| e.to_string())?;
        if !destination.is_file() {
            return Err("Running executable is unavailable".into());
        }
        let (_, original_sha256) =
            protocol::hash_reader(fs::File::open(&destination).map_err(|e| e.to_string())?)?;
        // Preflight writable destination without touching the running binary.
        let probe = destination
            .parent()
            .ok_or("Executable has no parent directory")?
            .join(format!(".stage-manager-write-test-{nonce}"));
        let file=fs::OpenOptions::new().write(true).create_new(true).open(&probe)
            .map_err(|_|"This application folder is not writable. Download an installer from GitHub releases.")?;
        drop(file);
        fs::remove_file(&probe).map_err(|e| e.to_string())?;
        let mut response = agent(180)
            .get(&offer.release.manifest().url)
            .header(
                "User-Agent",
                concat!("StageManager/", env!("CARGO_PKG_VERSION")),
            )
            .call()
            .map_err(|e| e.to_string())?;
        let path = dir.join("payload.exe");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        let count = std::io::copy(
            &mut response
                .body_mut()
                .as_reader()
                .take(offer.release.manifest().size + 1),
            &mut file,
        )
        .map_err(|e| e.to_string())?;
        file.flush()
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        if count != offer.release.manifest().size {
            return Err("Update download size mismatch".into());
        }
        protocol::verify_payload(
            &offer.release,
            fs::File::open(&path).map_err(|e| e.to_string())?,
        )?;
        fs::copy(&destination, dir.join("runner.exe")).map_err(|e| e.to_string())?;
        Ok(Prepared {
            directory: dir.clone(),
            destination,
            original_sha256,
            offer,
        })
    })();
    if result.is_err() {
        cleanup_directory(&dir);
    }
    result
}
pub fn cleanup_directory(dir: &Path) {
    // Only known files in an updater-owned leaf directory; no recursive deletion.
    for name in ["payload.exe", "runner.exe", "plan.json"] {
        let _ = fs::remove_file(dir.join(name));
    }
    let _ = fs::remove_dir(dir);
}

fn cleanup_stale() {
    use std::os::windows::fs::MetadataExt;
    let Ok(root) = updates_root() else {
        return;
    };
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten().take(20) {
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !meta.is_dir()
            || meta.file_attributes() & 0x400 != 0
            || !entry.file_name().to_string_lossy().starts_with("update-")
        {
            continue;
        }
        if meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d > Duration::from_secs(24 * 60 * 60))
        {
            cleanup_directory(&entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_plain_http_before_any_connection() {
        assert!(agent(1).get("http://127.0.0.1/").call().is_err());
    }
    #[test]
    fn failed_checks_clear_stale_offers_and_allow_retry() {
        let mut c = Controller::default();
        let (tx, rx) = mpsc::channel();
        c.receiver = Some(rx);
        c.busy = true;
        tx.send(Event::Checked(Err("offline".into()))).unwrap();
        assert!(c.poll().is_none());
        assert!(!c.busy);
        assert!(c.offer.is_none());
        assert!(c.status.contains("offline"));
    }
    #[test]
    fn disabled_automatic_checks_do_not_remove_manual_check_capability() {
        let mut c = Controller::default();
        assert!(!c.auto_due(false));
        c.start_check_with(|| Ok(None));
        assert!(c.busy);
        let until = Instant::now() + Duration::from_secs(1);
        while c.busy && Instant::now() < until {
            c.poll();
            std::thread::yield_now();
        }
        assert!(!c.busy);
        assert!(c.status.contains("You're up to date"));
    }
    #[test]
    fn automatic_checks_respect_opt_out_and_busy_state() {
        let mut c = Controller {
            next: Instant::now(),
            ..Default::default()
        };
        assert!(!c.auto_due(false));
        assert!(c.auto_due(true));
        c.busy = true;
        assert!(!c.auto_due(true));
    }
    #[test]
    fn failures_reenable_actions_without_changing_the_application() {
        let mut c = Controller {
            busy: true,
            ..Default::default()
        };
        c.failed("restore failed".into());
        assert!(!c.busy);
        assert!(c.status.contains("Nothing was replaced"));
    }
}
