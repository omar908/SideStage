//! Executable identity shared by app rules and exclusions; never derive it from a title.
pub fn key(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}
pub fn same(a: &str, b: &str) -> bool {
    key(a) == key(b)
}
pub fn valid(path: &str) -> bool {
    let p = key(path);
    let bytes = p.as_bytes();
    let drive = bytes.get(1) == Some(&b':')
        && bytes.get(2) == Some(&b'\\')
        && bytes[0].is_ascii_alphabetic();
    p.len() <= 32768
        && !p.chars().any(char::is_control)
        && p.ends_with(".exe")
        && (drive || p.starts_with("\\\\"))
}
