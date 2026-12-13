//! Immutable, byte-for-byte preference snapshots. Recovery journals are never accessed.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
const KEEP: usize = 8;
pub(super) fn preserve(path: &Path, kind: &str, bytes: &[u8]) -> Result<(), String> {
    let directory = path.with_extension("backups");
    fs::create_dir_all(&directory)
        .map_err(|e| format!("Create preferences backup directory: {e}"))?;
    let digest = format!("{:x}", Sha256::digest(bytes));
    let suffix = format!("-{digest}.json");
    let prefix = format!("{kind}-");
    let mut existing = Vec::new();
    for item in fs::read_dir(&directory).map_err(|e| e.to_string())? {
        let item = item.map_err(|e| e.to_string())?;
        let name = item.file_name().to_string_lossy().into_owned();
        let managed = name
            .strip_prefix(&prefix)
            .and_then(|tail| tail.split_once('-'))
            .is_some_and(|(stamp, digest)| {
                stamp.len() == 39
                    && stamp.bytes().all(|b| b.is_ascii_digit())
                    && digest.strip_suffix(".json").is_some_and(|hash| {
                        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
                    })
            });
        if item.file_type().map_err(|e| e.to_string())?.is_file() && managed {
            if name.ends_with(&suffix) && fs::read(item.path()).is_ok_and(|saved| saved == bytes) {
                return Ok(());
            }
            existing.push((name, item.path()));
        }
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let destination = directory.join(format!("{kind}-{stamp:039}-{digest}.json"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
        .map_err(|e| format!("Create preferences backup: {e}"))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("Write preferences backup: {e}"))?;
    drop(file);
    existing.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old) in existing.into_iter().skip(KEEP - 1) {
        fs::remove_file(old).map_err(|e| format!("Rotate preferences backup: {e}"))?;
    }
    Ok(())
}
