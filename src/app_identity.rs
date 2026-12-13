//! App identity: package family + relative executable for MSIX; absolute path otherwise.
//! Exact window lifetime/placement identity is deliberately separate.
use windows_sys::Win32::{Foundation::*, Storage::Packaging::Appx::*, System::Threading::*};

fn normalized(value: &str) -> String {
    value.replace('/', "\\").to_lowercase()
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn query(mut call: impl FnMut(*mut u32, *mut u16) -> u32) -> Option<String> {
    let mut length = 0;
    if call(&mut length, std::ptr::null_mut()) != ERROR_INSUFFICIENT_BUFFER
        || !(2..=32768).contains(&length)
    {
        return None;
    }
    let mut buffer = vec![0; length as usize];
    if call(&mut length, buffer.as_mut_ptr()) != ERROR_SUCCESS || length as usize > buffer.len() {
        return None;
    }
    let end = buffer.iter().position(|c| *c == 0)?;
    String::from_utf16(&buffer[..end]).ok()
}
fn family(full_name: &str) -> Option<String> {
    let full = wide(full_name);
    query(|length, value| unsafe { PackageFamilyNameFromFullName(full.as_ptr(), length, value) })
}
fn valid_family(value: &str) -> bool {
    let value = wide(value);
    let mut name = [0; 256];
    let mut publisher = [0; 256];
    let mut name_length = name.len() as u32;
    let mut publisher_length = publisher.len() as u32;
    unsafe {
        PackageNameAndPublisherIdFromFamilyName(
            value.as_ptr(),
            &mut name_length,
            name.as_mut_ptr(),
            &mut publisher_length,
            publisher.as_mut_ptr(),
        ) == ERROR_SUCCESS
    }
}
fn valid_relative(relative: &str) -> bool {
    relative.ends_with(".exe")
        && !relative
            .chars()
            .any(|c| c.is_control() || matches!(c, ':' | '!'))
        && relative
            .split('\\')
            .all(|p| !p.is_empty() && p != "." && p != "..")
}
fn package_key(full_name: &str, relative: &str) -> Option<String> {
    let relative = normalized(relative);
    valid_relative(&relative).then_some(())?;
    Some(format!(
        "msix:{}!{}",
        family(full_name)?.to_lowercase(),
        relative
    ))
}
/// Migrate old WindowsApps paths even after that package version has been removed.
/// Windows parses the package full name; we do not strip version-like substrings.
fn legacy_package(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    if bytes.get(1) != Some(&b':') || !bytes.first()?.is_ascii_alphabetic() {
        return None;
    }
    let tail = path.get(2..)?;
    let tail = tail
        .strip_prefix("\\program files\\windowsapps\\")
        .or_else(|| tail.strip_prefix("\\windowsapps\\"))?;
    let (full, relative) = tail.split_once('\\')?;
    package_key(full, relative)
}
pub fn key(value: &str) -> String {
    let value = normalized(value);
    if value.starts_with("msix:") {
        value
    } else {
        legacy_package(&value).unwrap_or(value)
    }
}
pub fn same(a: &str, b: &str) -> bool {
    key(a) == key(b)
}
pub fn valid(value: &str) -> bool {
    let p = key(value);
    if p.len() > 32768 || p.chars().any(char::is_control) {
        return false;
    }
    if let Some(package) = p.strip_prefix("msix:") {
        return package
            .split_once('!')
            .is_some_and(|(family, relative)| valid_family(family) && valid_relative(relative));
    }
    let bytes = p.as_bytes();
    let drive = bytes.get(1) == Some(&b':')
        && bytes.get(2) == Some(&b'\\')
        && bytes[0].is_ascii_alphabetic();
    p.ends_with(".exe") && (drive || p.starts_with("\\\\"))
}
/// Prefer the OS-reported package root, including packages installed outside WindowsApps.
/// Failed queries fall back to the existing executable identity, never just an app title.
pub fn for_process(pid: u32, image: &str) -> String {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return key(image);
        }
        let full = query(|length, value| GetPackageFullName(process, length, value));
        CloseHandle(process);
        if let Some(full) = full {
            let full_wide = wide(&full);
            if let Some(root) =
                query(|length, value| GetPackagePathByFullName(full_wide.as_ptr(), length, value))
            {
                let prefix = format!("{}\\", normalized(&root).trim_end_matches('\\'));
                if let Some(relative) = normalized(image).strip_prefix(&prefix) {
                    if let Some(identity) = package_key(&full, relative) {
                        return identity;
                    }
                }
            }
        }
    }
    key(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    const OLD: &str = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1201.5006.0_x64__2p2nqsd0c76g0\app\ChatGPT.exe";
    const NEW: &str =
        r"D:\WindowsApps\OpenAI.Codex_26.1209.2770.0_arm64__2p2nqsd0c76g0\app\ChatGPT.exe";
    #[test]
    fn package_updates_architecture_and_install_drive_keep_identity() {
        assert_eq!(key(OLD), "msix:openai.codex_2p2nqsd0c76g0!app\\chatgpt.exe");
        assert!(same(OLD, NEW));
        assert!(valid(&key(OLD)));
        assert!(same(OLD, &key(NEW)));
        assert!(same(OLD, &NEW.replace('\\', "/").to_uppercase()));
    }
    #[test]
    fn package_identity_keeps_publisher_package_and_relative_executable_distinct() {
        for other in [
            NEW.replace("OpenAI.Codex", "Other.App"),
            NEW.replace("2p2nqsd0c76g0", "8wekyb3d8bbwe"),
            NEW.replace("ChatGPT.exe", "Helper.exe"),
            NEW.replace(r"app\", r"other\"),
        ] {
            assert!(!same(OLD, &other));
        }
        assert!(!same(OLD, r"C:\Tools\ChatGPT.exe"));
    }
    #[test]
    fn ordinary_paths_and_package_lookalikes_are_not_collapsed() {
        assert!(same(r"C:\Apps\Editor.exe", "c:/apps/EDITOR.EXE"));
        assert!(!same(r"C:\Apps\Editor.exe", r"D:\Apps\Editor.exe"));
        let fake = OLD.replace(r"Program Files\WindowsApps", r"Users\Test\WindowsApps");
        assert!(!same(OLD, &fake));
        assert_eq!(
            for_process(u32::MAX, r"C:\Apps\Editor.exe"),
            r"c:\apps\editor.exe"
        );
    }
    #[test]
    fn malformed_package_keys_and_relative_paths_are_rejected() {
        for bad in [
            "msix:bad!app.exe",
            "msix:openai.codex_2p2nqsd0c76g0!../app.exe",
            "msix:openai.codex_2p2nqsd0c76g0!C:/app.exe",
            "msix:openai.codex_2p2nqsd0c76g0!app/../app.exe",
            "msix:openai.codex_2p2nqsd0c76g0!app//app.exe",
        ] {
            assert!(!valid(bad), "{bad}");
        }
    }
}
