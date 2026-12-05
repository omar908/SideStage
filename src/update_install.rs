//! The copied update runner owns only installation. It never kills the guard or edits recovery/preferences.
use crate::{
    platform::{wide, Handle},
    updater::{Plan, Prepared},
};
use stage_manager_prototype::update_protocol as protocol;
use std::os::windows::{ffi::OsStrExt, process::CommandExt};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::Threading::*};
fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
pub fn launch(prepared: &Prepared, guard: u32) -> Result<(), String> {
    let plan = Plan {
        schema: 1,
        manifest: prepared.offer.manifest.clone(),
        signature: prepared.offer.signature.clone(),
        destination: prepared.destination.clone(),
        original_sha256: prepared.original_sha256.clone(),
        parent: std::process::id(),
        guard,
    };
    let path = prepared.directory.join("plan.json");
    fs::write(&path, serde_json::to_vec(&plan).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Command::new(prepared.directory.join("runner.exe"))
        .arg("--apply-update")
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Start update runner: {e}"))?;
    Ok(())
}
fn wait_process(pid: u32) -> Result<(), String> {
    if pid == std::process::id() {
        return Err("Invalid updater process identity".into());
    }
    let handle = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        if unsafe { GetLastError() } == ERROR_INVALID_PARAMETER {
            return Ok(());
        }
        return Err("Cannot wait for the application/recovery guard; update cancelled".into());
    }
    let handle = Handle(handle);
    if unsafe { WaitForSingleObject(handle.0, 30_000) } != WAIT_OBJECT_0 {
        return Err("Application or recovery guard is still running; nothing was replaced".into());
    }
    Ok(())
}
fn exclusive_instance() -> Result<Handle, String> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        match crate::recovery::instance_lock() {
            Ok(lock) => return Ok(lock),
            Err(e) if Instant::now() >= until => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}
fn executable(path: &Path) -> Result<(), String> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    use std::io::{Read, Seek, SeekFrom};
    let mut dos = [0u8; 64];
    f.read_exact(&mut dos).map_err(|e| e.to_string())?;
    if &dos[..2] != b"MZ" {
        return Err("Update is not a Windows executable".into());
    }
    let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap()) as u64;
    if offset > 1024 * 1024 {
        return Err("Invalid executable header".into());
    }
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut pe = [0u8; 6];
    f.read_exact(&mut pe).map_err(|e| e.to_string())?;
    if &pe[..4] != b"PE\0\0" || u16::from_le_bytes([pe[4], pe[5]]) != 0x8664 {
        return Err("Update architecture is not Windows x64".into());
    }
    Ok(())
}
pub fn apply(args: &[String]) -> Result<(), String> {
    if args.len() != 1 {
        return Err("Invalid update runner arguments".into());
    }
    let path = PathBuf::from(&args[0]);
    let dir = path.parent().ok_or("Update plan has no directory")?;
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.len() > 64 * 1024 {
        return Err("Update plan exceeds size limit".into());
    }
    let plan: Plan = serde_json::from_slice(&bytes).map_err(|_| "Invalid update plan")?;
    if plan.schema != 1
        || !plan.destination.is_absolute()
        || plan
            .destination
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("exe"))
    {
        return Err("Invalid update destination".into());
    }
    let key = protocol::public_key(include_str!("../release/update-public-key.txt"))?;
    let release = protocol::verify_manifest(
        &plan.manifest,
        &plan.signature,
        &key,
        crate::updater::CURRENT,
    )?
    .ok_or("Update is not newer than this application")?;
    let payload = dir.join("payload.exe");
    protocol::verify_payload(
        &release,
        fs::File::open(&payload).map_err(|e| e.to_string())?,
    )?;
    executable(&payload)?;
    wait_process(plan.parent)?;
    wait_process(plan.guard)?;
    let lock = exclusive_instance()?;
    let backup = replace_checked(&plan.destination, &payload, &release, &plan.original_sha256)?;
    update_installed_version(&plan.destination, &release.manifest().version);
    drop(lock);
    if let Err(error) = Command::new(&plan.destination)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        let rollback = unsafe {
            MoveFileExW(
                wide_path(&backup).as_ptr(),
                wide_path(&plan.destination).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if rollback != 0 {
            update_installed_version(&plan.destination, crate::updater::CURRENT);
        }
        return Err(format!("Updated app could not start: {error}. Previous version restored: {}. Start it manually.",rollback!=0));
    }
    // The runner cannot delete its own loaded executable. Clean known remnants on a later startup.
    let _ = fs::remove_file(payload);
    let _ = fs::remove_file(path);
    Ok(())
}
fn replace_checked(
    destination: &Path,
    payload: &Path,
    release: &protocol::VerifiedRelease,
    expected_hash: &str,
) -> Result<PathBuf, String> {
    protocol::verify_payload(release, fs::File::open(payload).map_err(|e| e.to_string())?)?;
    let (_, current_hash) =
        protocol::hash_reader(fs::File::open(destination).map_err(|e| e.to_string())?)?;
    if current_hash != expected_hash {
        return Err("Application changed since confirmation; update cancelled".into());
    }
    let parent = destination
        .parent()
        .ok_or("Application directory unavailable")?;
    let staged = parent.join(format!(".stage-manager-update-{}.new", std::process::id()));
    let backup = destination.with_extension("exe.previous");
    if staged.exists() {
        return Err("Update staging file already exists".into());
    }
    {
        let mut input = fs::File::open(payload).map_err(|e| e.to_string())?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)
            .map_err(|e| e.to_string())?;
        std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
        output.sync_all().map_err(|e| e.to_string())?;
    }
    protocol::verify_payload(release, fs::File::open(&staged).map_err(|e| e.to_string())?)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let failure = loop {
        let replaced = unsafe {
            ReplaceFileW(
                wide_path(destination).as_ptr(),
                wide_path(&staged).as_ptr(),
                wide_path(&backup).as_ptr(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if replaced != 0 {
            break None;
        }
        let code = unsafe { GetLastError() };
        if ![ERROR_SHARING_VIOLATION, ERROR_ACCESS_DENIED].contains(&code)
            || Instant::now() >= deadline
            || !destination.is_file()
            || !staged.is_file()
        {
            break Some(code);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if let Some(code) = failure {
        let error = format!(
            "Replace application: {}",
            std::io::Error::from_raw_os_error(code as i32)
        );
        if !destination.exists() && backup.is_file() {
            unsafe {
                MoveFileExW(
                    wide_path(&backup).as_ptr(),
                    wide_path(destination).as_ptr(),
                    MOVEFILE_WRITE_THROUGH,
                );
            }
        }
        if destination.exists() {
            let _ = fs::remove_file(&staged);
        }
        return Err(format!(
            "{error}. Start the previous executable manually; a recovery copy is kept at {}",
            backup.display()
        ));
    }
    Ok(backup)
}
fn update_installed_version(destination: &Path, version: &str) {
    use windows_sys::Win32::System::Registry::*;
    unsafe {
        let mut directory = [0u16; 32768];
        let mut bytes = (directory.len() * 2) as u32;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            wide("Software\\StageManagerPrototype").as_ptr(),
            wide("InstallDir").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            directory.as_mut_ptr() as _,
            &mut bytes,
        ) != ERROR_SUCCESS
        {
            return;
        }
        let len = directory
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(directory.len());
        let install = PathBuf::from(String::from_utf16_lossy(&directory[..len]));
        if install.canonicalize().ok() != destination.parent().and_then(|p| p.canonicalize().ok())
            || !install.is_dir()
        {
            return;
        }
        let value = wide(version);
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\StageManagerPrototype")
                .as_ptr(),
            wide("DisplayVersion").as_ptr(),
            REG_SZ,
            value.as_ptr() as _,
            (value.len() * 2) as u32,
        );
    }
}
pub fn releases_link(owner: HWND) {
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            owner,
            wide("open").as_ptr(),
            wide(crate::updater::RELEASES).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn signed_payload(bytes: &[u8]) -> protocol::VerifiedRelease {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use ed25519_dalek::{Signer, SigningKey};
        let key = SigningKey::from_bytes(&[19; 32]);
        let (size, sha256) = protocol::hash_reader(bytes).unwrap();
        let m = protocol::Manifest {
            schema: 1,
            version: "0.2.0".into(),
            target: protocol::TARGET.into(),
            url: protocol::asset_url("0.2.0"),
            size,
            sha256,
        };
        let b = serde_json::to_vec(&m).unwrap();
        let sig = STANDARD.encode(key.sign(&b).to_bytes());
        protocol::verify_manifest(&b, sig.as_bytes(), &key.verifying_key(), "0.1.0")
            .unwrap()
            .unwrap()
    }
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = std::env::temp_dir()
                .join(format!("stage-update-test-{}-{nonce}", std::process::id()));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
        fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let p = self.0.join(name);
            fs::write(&p, bytes).unwrap();
            p
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for e in fs::read_dir(&self.0).unwrap().flatten() {
                if e.file_type().unwrap().is_file() {
                    let _ = fs::remove_file(e.path());
                }
            }
            let _ = fs::remove_dir(&self.0);
        }
    }
    #[test]
    fn native_replacement_preserves_a_backup_and_accepts_the_next_update() {
        let f = Fixture::new();
        let app = f.file("fixture.exe", b"original");
        let payload = f.file("payload.exe", b"new");
        let (_, hash) = protocol::hash_reader(&b"original"[..]).unwrap();
        let backup = replace_checked(&app, &payload, &signed_payload(b"new"), &hash).unwrap();
        assert_eq!(fs::read(&app).unwrap(), b"new");
        assert_eq!(fs::read(&backup).unwrap(), b"original");
        fs::write(&payload, b"next").unwrap();
        let (_, hash) = protocol::hash_reader(&b"new"[..]).unwrap();
        let backup = replace_checked(&app, &payload, &signed_payload(b"next"), &hash).unwrap();
        assert_eq!(fs::read(&app).unwrap(), b"next");
        assert_eq!(fs::read(backup).unwrap(), b"new");
    }
    #[test]
    fn replacement_waits_for_a_transient_file_lock_without_killing_any_process() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = Fixture::new();
        let app = f.file("fixture.exe", b"original");
        let payload = f.file("payload.exe", b"new");
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&app)
            .unwrap();
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            drop(locked);
        });
        let (_, hash) = protocol::hash_reader(&b"original"[..]).unwrap();
        replace_checked(&app, &payload, &signed_payload(b"new"), &hash).unwrap();
        thread.join().unwrap();
        assert_eq!(fs::read(app).unwrap(), b"new");
    }
    #[test]
    fn changed_original_or_tampered_payload_never_replaces_the_application() {
        let f = Fixture::new();
        let app = f.file("fixture.exe", b"original");
        let payload = f.file("payload.exe", b"new");
        assert!(replace_checked(&app, &payload, &signed_payload(b"new"), "wrong hash").is_err());
        fs::write(&payload, b"tampered").unwrap();
        let (_, hash) = protocol::hash_reader(&b"original"[..]).unwrap();
        assert!(replace_checked(&app, &payload, &signed_payload(b"new"), &hash).is_err());
        assert_eq!(fs::read(&app).unwrap(), b"original");
    }
    #[test]
    fn verifies_real_pe_architecture_without_running_it() {
        executable(&std::env::current_exe().unwrap()).unwrap();
        let f = Fixture::new();
        assert!(executable(&f.file("bad.exe", b"not a PE file")).is_err());
    }
    #[test]
    fn runner_rejects_missing_arguments() {
        assert!(apply(&[]).is_err());
    }
    #[test]
    fn runner_never_waits_on_itself() {
        assert!(wait_process(std::process::id()).is_err());
    }
}
