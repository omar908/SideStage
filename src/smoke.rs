use crate::{
    platform::{self, wide},
    recovery::{self, Session},
};
use std::{
    path::PathBuf,
    process::{Child, Command},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Dwm::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

fn pump() {
    unsafe {
        let mut msg = std::mem::zeroed();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    std::thread::sleep(Duration::from_millis(20));
}
fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> Result<(), String> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if check() {
            return Ok(());
        }
        pump();
    }
    Err("Smoke test timed out".into())
}

struct Fixture(HWND);
impl Drop for Fixture {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
struct Worker(Child);
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn run() -> Result<(), String> {
    platform::enable_dpi();
    let monitors = platform::monitors();
    let area = monitors.first().ok_or("No monitor")?.area;
    let h = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            wide("Prototype recovery test fixture").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            area.left + 50,
            area.top + 50,
            320,
            220,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if h.is_null() {
        return Err(platform::err("Create test fixture"));
    }
    let _fixture = Fixture(h);
    let original = unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        r
    };
    let dest = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            wide("Prototype thumbnail test").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            area.left + 400,
            area.top + 50,
            320,
            220,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if dest.is_null() {
        return Err(platform::err("Create thumbnail destination"));
    }
    let _destination = Fixture(dest);
    let thumb = platform::Thumbnail::register(dest, h)?;
    thumb.layout_clipped([0, 0, 300, 180], [0, 0, 300, 180]);
    let mut size = SIZE::default();
    if unsafe { DwmQueryThumbnailSourceSize(thumb.0, &mut size) } < 0 || size.cx <= 0 {
        return Err("DWM source size unavailable".into());
    }
    println!("PASS: native DWM thumbnail registration and source dimensions");
    let identity = platform::snapshot(
        h,
        &format!("StageManagerPrototype.IdentityTest.{}", std::process::id()),
    )?;
    let mut unrelated = identity.clone();
    unrelated.process_created = unrelated.process_created.wrapping_add(1);
    if platform::same_window(&unrelated) {
        return Err("Process identity mismatch was accepted".into());
    }
    platform::restore(&unrelated)?;
    if !platform::same_window(&identity) {
        return Err("Unrelated restore removed the real identity marker".into());
    }
    platform::restore(&identity)?;
    if platform::same_window(&identity) {
        return Err("Successful restore did not retire the marker".into());
    }
    println!("PASS: process identity mismatch is ignored; valid restoration retires the marker");
    let root = std::env::temp_dir().join(format!("stage-prototype-smoke-{}", std::process::id()));
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    for (mode, policy) in [
        (1, "normal"),
        (1, "crash"),
        (2, "crash"),
        (3, "crash"),
        (1, "hang"),
    ] {
        let dir = root.join(format!("{mode}-{policy}"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("recovery.json");
        let child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg("--test-worker")
            .arg((h as u64).to_string())
            .arg(&path)
            .arg(mode.to_string())
            .arg(policy)
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut worker = Worker(child);
        wait_until(Duration::from_secs(8), || dir.join("parked-ready").exists())?;
        wait_until(Duration::from_secs(3), || unsafe {
            match mode {
                1 => {
                    let mut r = RECT::default();
                    GetWindowRect(h, &mut r);
                    r.left < original.left - 100
                }
                2 => IsIconic(h) != 0,
                3 => IsWindowVisible(h) == 0,
                _ => false,
            }
        })?;
        if policy == "crash" {
            worker.0.kill().map_err(|e| e.to_string())?;
        }
        wait_until(Duration::from_secs(13), || {
            dir.join("guard-finished").exists()
        })?;
        wait_until(Duration::from_secs(4), || unsafe {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r);
            IsWindowVisible(h) != 0
                && IsIconic(h) == 0
                && r.left == original.left
                && r.top == original.top
                && r.right == original.right
                && r.bottom == original.bottom
        })?;
        if !recovery::load(&path)?.windows.is_empty() {
            return Err("Recovery journal still has test windows".into());
        }
        println!(
            "PASS: mode {mode}, {policy} recovery restores original visibility, position, size"
        );
    }
    println!("PASS: all recovery experiments; only test-owned windows were manipulated\nTest journals: {}",root.display());
    Ok(())
}

pub fn worker(args: &[String]) -> Result<(), String> {
    if args.len() != 4 {
        return Err("Invalid test worker arguments".into());
    }
    platform::enable_dpi();
    let h = args[0].parse::<u64>().map_err(|e| e.to_string())?;
    let path = PathBuf::from(&args[1]);
    let mode = args[2].parse::<usize>().map_err(|e| e.to_string())?;
    let mut session = Session::new(path.clone())?;
    session.apply(platform::hwnd(h), mode)?;
    std::fs::write(path.parent().unwrap().join("parked-ready"), b"ready")
        .map_err(|e| e.to_string())?;
    if args[3] == "normal" {
        std::thread::sleep(Duration::from_millis(500));
        return Ok(());
    }
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}
