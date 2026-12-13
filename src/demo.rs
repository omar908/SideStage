//! Optional source windows for manual live-preview testing; no other app is touched.
use crate::platform::{self, wide};
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicUsize, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64},
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};
static OPEN: AtomicUsize = AtomicUsize::new(0);
static INTERVAL: AtomicUsize = AtomicUsize::new(1000);

unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            OPEN.fetch_add(1, Ordering::Relaxed);
            SetTimer(h, 1, INTERVAL.load(Ordering::Relaxed) as u32, None);
            0
        }
        WM_TIMER => {
            InvalidateRect(h, null(), 0);
            0
        }
        WM_PAINT => {
            let mut ps = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            FillRect(dc, &r, GetSysColorBrush(COLOR_WINDOW));
            let ticks = GetTickCount64() / INTERVAL.load(Ordering::Relaxed) as u64;
            let text=wide(&format!("Live source: tick {ticks}\n\nThe number and progress bar change every second.\nCompare visible, off-screen, minimized, and hidden modes."));
            let scale = GetDpiForWindow(h).max(96) as f64 / 96.;
            let font = CreateFontW(
                -(18. * scale) as i32,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                0,
                0,
                wide("Segoe UI").as_ptr(),
            );
            let previous = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as i32);
            let mut text_area = RECT {
                left: 15,
                top: 15,
                right: r.right - 15,
                bottom: r.bottom - 45,
            };
            DrawTextW(
                dc,
                text.as_ptr(),
                (text.len() - 1) as i32,
                &mut text_area,
                DT_WORDBREAK | DT_NOPREFIX,
            );
            let bar = RECT {
                left: 15,
                top: r.bottom - 35,
                right: 15 + ((r.right - 30) as u64 * (ticks % 20) / 20) as i32,
                bottom: r.bottom - 15,
            };
            FillRect(dc, &bar, GetSysColorBrush(COLOR_HIGHLIGHT));
            SelectObject(dc, previous);
            DeleteObject(font);
            EndPaint(h, &ps);
            0
        }
        WM_DESTROY => {
            KillTimer(h, 1);
            if OPEN.fetch_sub(1, Ordering::Relaxed) == 1 {
                PostQuitMessage(0);
            }
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}

pub fn run() -> Result<(), String> {
    run_configured(4, 1000)
}
pub fn run_configured(count: usize, interval: u32) -> Result<(), String> {
    INTERVAL.store(interval as usize, Ordering::Relaxed);
    platform::enable_dpi();
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("StageManagerPrototype.Demo");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(platform::err("Register demo source"));
        }
        for i in 0..count as i32 {
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                wide(&format!("Live preview test source {}", i + 1)).as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                100 + (i % 8) * 80,
                100 + i * 80,
                520,
                320,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if h.is_null() {
                return Err(platform::err("Create demo source"));
            }
        }
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

/// Lifetime guard for benchmark-owned source processes only.
pub struct Sources(pub std::process::Child);
impl Sources {
    pub fn start() -> Result<Self, String> {
        Self::configured(4, 1000)
    }
    pub fn configured(count: usize, interval: u32) -> Result<Self, String> {
        use std::os::windows::process::CommandExt;
        let child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg("--perf-fixture")
            .arg(count.to_string())
            .arg(interval.to_string())
            .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
        let sources = Self(child);
        for _ in 0..100 {
            if platform::windows()
                .iter()
                .filter(|w| platform::pid(platform::hwnd(w.handle)) == sources.0.id())
                .count()
                == count
            {
                return Ok(sources);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err("Benchmark source windows did not become ready".into())
    }
}
impl Drop for Sources {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
