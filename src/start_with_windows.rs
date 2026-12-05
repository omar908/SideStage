//! Current-user logon registration; this module owns the Windows-specific approval format.
//! Only our SideStage value is read/written. Windows remains the source of truth.
use crate::platform::wide;
use std::{os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, System::Registry::*};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVAL: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "SideStage";
const DISABLED: [u8; 12] = [3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
struct Registry {
    run: String,
    approval: String,
    name: String,
}
impl Default for Registry {
    fn default() -> Self {
        Self {
            run: RUN.into(),
            approval: APPROVAL.into(),
            name: NAME.into(),
        }
    }
}
fn error(context: &str, code: u32) -> String {
    format!(
        "{context}: {}",
        std::io::Error::from_raw_os_error(code as i32)
    )
}
fn approval_enabled(value: Option<&[u8]>) -> Result<bool, String> {
    let Some(bytes) = value else {
        return Ok(true);
    };
    if bytes.len() != 12 {
        return Err(
            "Windows startup approval has an unsupported format; use Windows Startup apps.".into(),
        );
    }
    let state = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    match state {
        0 | 2 | 6 => Ok(true),
        3 | 7 => Ok(false),
        _ => Err("Windows startup approval is unrecognized; use Windows Startup apps.".into()),
    }
}
fn command(path: &Path) -> Result<Vec<u16>, String> {
    if !path.is_absolute() {
        return Err("Startup requires an absolute executable path".into());
    }
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    if raw.iter().any(|c| *c == 0 || *c == b'"' as u16) {
        return Err("Invalid startup executable path".into());
    }
    let mut value = vec![b'"' as u16];
    value.extend(raw);
    value.extend("\" --startup".encode_utf16());
    if value.len() > 260 {
        return Err("The executable path exceeds Windows' logon command limit. Use a shorter installation folder.".into());
    }
    value.push(0);
    Ok(value)
}
impl Registry {
    fn read(&self, path: &str, kind: u32) -> Result<Option<Vec<u8>>, String> {
        unsafe {
            let mut bytes = 0;
            let code = RegGetValueW(
                HKEY_CURRENT_USER,
                wide(path).as_ptr(),
                wide(&self.name).as_ptr(),
                kind,
                null_mut(),
                null_mut(),
                &mut bytes,
            );
            if code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND {
                return Ok(None);
            }
            if code != ERROR_SUCCESS {
                return Err(error("Read Windows startup registration", code));
            }
            if bytes > 4096 {
                return Err("Windows startup registration exceeds its supported size".into());
            }
            let mut data = vec![0u8; bytes as usize];
            let code = RegGetValueW(
                HKEY_CURRENT_USER,
                wide(path).as_ptr(),
                wide(&self.name).as_ptr(),
                kind,
                null_mut(),
                data.as_mut_ptr() as _,
                &mut bytes,
            );
            if code != ERROR_SUCCESS {
                return Err(error("Read Windows startup registration", code));
            }
            data.truncate(bytes as usize);
            Ok(Some(data))
        }
    }
    fn write(&self, path: &str, kind: u32, data: &[u8]) -> Result<(), String> {
        unsafe {
            let code = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(path).as_ptr(),
                wide(&self.name).as_ptr(),
                kind,
                data.as_ptr() as _,
                data.len() as u32,
            );
            if code == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(error("Save Windows startup registration", code))
            }
        }
    }
    fn delete_approval(&self) -> Result<(), String> {
        unsafe {
            let code = RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                wide(&self.approval).as_ptr(),
                wide(&self.name).as_ptr(),
            );
            if [ERROR_SUCCESS, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND].contains(&code) {
                Ok(())
            } else {
                Err(error("Enable Windows startup", code))
            }
        }
    }
    fn enabled(&self) -> Result<bool, String> {
        let run = self.read(&self.run, RRF_RT_REG_SZ)?;
        let approved = self.read(&self.approval, RRF_RT_REG_BINARY)?;
        Ok(run.is_some() && approval_enabled(approved.as_deref())?)
    }
    fn write_command(&self, path: &Path) -> Result<(), String> {
        let utf16 = command(path)?;
        let data: Vec<u8> = utf16.into_iter().flat_map(u16::to_le_bytes).collect();
        self.write(&self.run, REG_SZ, &data)
    }
    fn ensure_disabled(&self, path: &Path) -> Result<(), String> {
        // Validate before any mutation. Never repoint an already registered copy.
        command(path)?;
        if self.read(&self.run, RRF_RT_REG_SZ)?.is_some() {
            return Ok(());
        }
        // Write disabled BEFORE creating Run so a partial failure cannot enable logon launch.
        let approval = self.read(&self.approval, RRF_RT_REG_BINARY)?;
        if approval_enabled(approval.as_deref())? {
            self.write(&self.approval, REG_BINARY, &DISABLED)?;
        }
        self.write_command(path)
    }
    fn set(&self, path: &Path, enabled: bool) -> Result<(), String> {
        command(path)?;
        let approval = self.read(&self.approval, RRF_RT_REG_BINARY)?;
        approval_enabled(approval.as_deref())?; // Preserve unknown Windows states rather than guessing.
        if enabled {
            // Keep the old effective state if command registration fails.
            self.write_command(path)?;
            self.delete_approval()?;
        } else {
            self.write(&self.approval, REG_BINARY, &DISABLED)?;
            if self.read(&self.run, RRF_RT_REG_SZ)?.is_none() {
                self.write_command(path)?;
            }
        }
        Ok(())
    }
    fn register_installed(&self, path: &Path) -> Result<(), String> {
        self.ensure_disabled(path)?;
        self.write_command(path)
    }
    fn allows(&self, path: &Path) -> Result<bool, String> {
        Ok(self.enabled()? && self.matches(path)?)
    }
    fn matches(&self, path: &Path) -> Result<bool, String> {
        let expected = command(path)?;
        let Some(value) = self.read(&self.run, RRF_RT_REG_SZ)? else {
            return Ok(false);
        };
        let actual: Vec<u16> = value
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|c| *c != 0)
            .collect();
        Ok(unsafe {
            windows_sys::Win32::Globalization::CompareStringOrdinal(
                actual.as_ptr(),
                actual.len() as i32,
                expected.as_ptr(),
                (expected.len() - 1) as i32,
                1,
            )
        } == windows_sys::Win32::Globalization::CSTR_EQUAL)
    }
}
pub fn enabled() -> Result<bool, String> {
    Registry::default().enabled()
}
pub fn ensure_registered() -> Result<(), String> {
    Registry::default().ensure_disabled(&std::env::current_exe().map_err(|e| e.to_string())?)
}
pub fn set(enabled: bool) -> Result<(), String> {
    Registry::default().set(
        &std::env::current_exe().map_err(|e| e.to_string())?,
        enabled,
    )
}
pub fn register_installed() -> Result<(), String> {
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    let registry = Registry::default();
    registry.register_installed(&path)
}
pub fn allows_startup() -> Result<bool, String> {
    Registry::default().allows(&std::env::current_exe().map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture {
        registry: Registry,
        root: String,
    }
    impl Fixture {
        fn new() -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = format!(
                r"Software\StageManagerPrototype\Tests\Startup-{}-{nonce}",
                std::process::id()
            );
            Self {
                registry: Registry {
                    run: format!(r"{root}\Run"),
                    approval: format!(r"{root}\Approval"),
                    name: NAME.into(),
                },
                root,
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert!(self
                .root
                .starts_with(r"Software\StageManagerPrototype\Tests\Startup-"));
            unsafe {
                RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.root).as_ptr());
            }
        }
    }
    #[test]
    fn discoverable_registration_starts_disabled_and_preserves_os_choices() {
        let f = Fixture::new();
        let r = &f.registry;
        let path = Path::new(r"C:\Apps\SideStage.exe");
        assert!(!r.enabled().unwrap());
        r.ensure_disabled(path).unwrap();
        assert!(!r.enabled().unwrap());
        assert!(r.read(&r.run, RRF_RT_REG_SZ).unwrap().is_some());
        r.set(path, true).unwrap();
        assert!(r.enabled().unwrap());
        r.ensure_disabled(Path::new(r"D:\Other Copy\SideStage.exe"))
            .unwrap();
        assert!(r.enabled().unwrap());
        assert!(r.allows(path).unwrap());
        // Simulate Task Manager disabling and enabling without going through our setting.
        r.write(&r.approval, REG_BINARY, &DISABLED).unwrap();
        assert!(!r.enabled().unwrap());
        r.delete_approval().unwrap();
        assert!(r.enabled().unwrap());
        r.set(path, false).unwrap();
        assert!(!r.enabled().unwrap());
        assert!(r.read(&r.run, RRF_RT_REG_SZ).unwrap().is_some());
    }
    #[test]
    fn explicit_enable_can_choose_a_new_copy_without_starting_a_process() {
        let f = Fixture::new();
        let r = &f.registry;
        let old = Path::new(r"C:\Old\stage-manager-prototype.exe");
        let new = Path::new(r"C:\Apps\SideStage.exe");
        r.ensure_disabled(old).unwrap();
        r.set(new, true).unwrap();
        assert!(!r.allows(old).unwrap());
        assert!(r.allows(new).unwrap());
    }
    #[test]
    fn installer_refresh_preserves_enabled_and_disabled_choices() {
        let f = Fixture::new();
        let r = &f.registry;
        let old = Path::new(r"C:\Old\stage-manager-prototype.exe");
        let new = Path::new(r"C:\Apps\SideStage.exe");
        r.register_installed(old).unwrap();
        assert!(!r.enabled().unwrap());
        r.register_installed(new).unwrap();
        assert!(!r.enabled().unwrap());
        assert!(r.matches(new).unwrap());
        r.set(old, true).unwrap();
        r.register_installed(new).unwrap();
        assert!(r.allows(new).unwrap());
        assert!(!r.allows(old).unwrap());
        assert!(r.allows(Path::new(r"c:\apps\sidestage.EXE")).unwrap());
    }
    #[test]
    fn unknown_approval_state_is_preserved_and_reported() {
        let f = Fixture::new();
        let r = &f.registry;
        let p = Path::new(r"C:\Apps\SideStage.exe");
        r.ensure_disabled(p).unwrap();
        let unknown = [99u8; 12];
        r.write(&r.approval, REG_BINARY, &unknown).unwrap();
        assert!(r.enabled().is_err());
        assert!(r.set(p, true).is_err());
        assert_eq!(
            r.read(&r.approval, RRF_RT_REG_BINARY).unwrap().unwrap(),
            unknown
        );
    }
    #[test]
    fn startup_commands_quote_unicode_and_spaces_and_reject_invalid_paths() {
        let value = command(Path::new(r"C:\My Apps\窗口\SideStage.exe")).unwrap();
        assert_eq!(
            String::from_utf16_lossy(&value[..value.len() - 1]),
            "\"C:\\My Apps\\窗口\\SideStage.exe\" --startup"
        );
        assert!(command(Path::new("relative.exe")).is_err());
        assert!(command(Path::new(&format!(
            "C:\\{}\\SideStage.exe",
            "x".repeat(260)
        )))
        .is_err());
    }
    #[test]
    fn known_windows_approval_variants_are_read_without_rewriting() {
        for flag in [0u32, 2, 3, 6, 7] {
            let mut bytes = [0u8; 12];
            bytes[..4].copy_from_slice(&flag.to_le_bytes());
            assert_eq!(
                approval_enabled(Some(&bytes)).unwrap(),
                matches!(flag, 0 | 2 | 6)
            );
        }
        assert!(approval_enabled(Some(&[3; 2])).is_err());
    }
}
