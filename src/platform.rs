use crate::model::SavedWindow;
use std::{mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{ProcessStatus::*, Threading::*},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn hwnd(n: u64) -> HWND {
    n as usize as HWND
}
pub fn err(context: &str) -> String {
    format!("{context}: {}", std::io::Error::last_os_error())
}
pub fn enable_dpi() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn process(pid: u32) -> Result<Handle, String> {
    let h = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if h.is_null() {
        Err(err("OpenProcess"))
    } else {
        Ok(Handle(h))
    }
}
fn ticks(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}
pub fn times(handle: HANDLE) -> Option<(u64, u64)> {
    let (mut c, mut e, mut k, mut u) = unsafe { std::mem::zeroed() };
    if unsafe { GetProcessTimes(handle, &mut c, &mut e, &mut k, &mut u) } == 0 {
        return None;
    }
    Some((ticks(c), ticks(k) + ticks(u)))
}
pub fn memory(handle: HANDLE) -> usize {
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    unsafe {
        K32GetProcessMemoryInfo(
            handle,
            &mut counters,
            size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        );
    }
    counters.WorkingSetSize
}
pub fn pid(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, &mut pid);
    }
    pid
}
pub fn title(h: HWND) -> String {
    let mut text = vec![0u16; 512];
    let n = unsafe { GetWindowTextW(h, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}

#[derive(Clone)]
pub struct Candidate {
    pub handle: u64,
    pub title: String,
}
pub fn windows() -> Vec<Candidate> {
    unsafe extern "system" fn collect(h: HWND, data: LPARAM) -> i32 {
        if IsWindowVisible(h) == 0
            || !GetWindow(h, GW_OWNER).is_null()
            || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
            || pid(h) == GetCurrentProcessId()
            || h == GetShellWindow()
        {
            return 1;
        }
        let mut cloaked: u32 = 0;
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as _, 4);
        let title = title(h);
        if cloaked == 0 && !title.trim().is_empty() {
            (*(data as *mut Vec<Candidate>)).push(Candidate {
                handle: h as u64,
                title,
            });
        }
        1
    }
    let mut out = Vec::new();
    unsafe {
        EnumWindows(Some(collect), &mut out as *mut _ as isize);
    }
    out
}

#[derive(Clone)]
pub struct Monitor {
    pub area: RECT,
    pub label: String,
}
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut info as *mut _ as _) != 0 {
            let n = info.szDevice.iter().position(|x| *x == 0).unwrap_or(32);
            (*(data as *mut Vec<Monitor>)).push(Monitor {
                area: info.monitorInfo.rcWork,
                label: String::from_utf16_lossy(&info.szDevice[..n]),
            });
        }
        1
    }
    let mut out = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            std::ptr::null(),
            Some(collect),
            &mut out as *mut _ as isize,
        );
    }
    out
}

pub fn snapshot(h: HWND, property: &str) -> Result<SavedWindow, String> {
    let pid = pid(h);
    let p = process(pid)?;
    let created = times(p.0)
        .ok_or_else(|| err("Read target process identity"))?
        .0;
    let mut placement: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    placement.length = size_of::<WINDOWPLACEMENT>() as u32;
    if unsafe { GetWindowPlacement(h, &mut placement) } == 0 {
        return Err(err("GetWindowPlacement"));
    }
    if unsafe { SetPropW(h, wide(property).as_ptr(), 1usize as HANDLE) } == 0 {
        return Err(err(
            "Cannot mark window (elevated/protected apps are unsupported)",
        ));
    }
    let r = placement.rcNormalPosition;
    Ok(SavedWindow {
        hwnd: h as u64,
        pid,
        process_created: created,
        property: property.into(),
        flags: placement.flags,
        show: placement.showCmd,
        min: [placement.ptMinPosition.x, placement.ptMinPosition.y],
        max: [placement.ptMaxPosition.x, placement.ptMaxPosition.y],
        normal: [r.left, r.top, r.right, r.bottom],
    })
}

pub fn same_window(saved: &SavedWindow) -> bool {
    let h = hwnd(saved.hwnd);
    unsafe {
        if IsWindow(h) == 0
            || pid(h) != saved.pid
            || GetPropW(h, wide(&saved.property).as_ptr()) as usize != 1
        {
            return false;
        }
    }
    process(saved.pid)
        .ok()
        .and_then(|p| times(p.0))
        .is_some_and(|t| t.0 == saved.process_created)
}

pub fn restore(saved: &SavedWindow) -> Result<(), String> {
    if !same_window(saved) {
        return Ok(());
    }
    reveal(saved)?;
    unsafe {
        RemovePropW(hwnd(saved.hwnd), wide(&saved.property).as_ptr());
    }
    Ok(())
}

/// Restore placement while retaining the recovery identity and journal entry.
pub fn reveal(saved: &SavedWindow) -> Result<(), String> {
    if !same_window(saved) {
        return Err("Managed source closed or changed identity".into());
    }
    let h = hwnd(saved.hwnd);
    let r = saved.normal;
    let p = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        flags: saved.flags | WPF_ASYNCWINDOWPLACEMENT,
        showCmd: saved.show,
        ptMinPosition: POINT {
            x: saved.min[0],
            y: saved.min[1],
        },
        ptMaxPosition: POINT {
            x: saved.max[0],
            y: saved.max[1],
        },
        rcNormalPosition: RECT {
            left: r[0],
            top: r[1],
            right: r[2],
            bottom: r[3],
        },
    };
    if unsafe { SetWindowPlacement(h, &p) } == 0 {
        return Err(err("Restore window"));
    }
    Ok(())
}

pub fn change(h: HWND, mode: usize) -> Result<(), String> {
    unsafe {
        match mode {
            1 => {
                let mut r = RECT::default();
                if GetWindowRect(h, &mut r) == 0 {
                    return Err(err("Read window bounds"));
                }
                if IsZoomed(h) != 0 || IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
                    let mut placement = WINDOWPLACEMENT {
                        length: size_of::<WINDOWPLACEMENT>() as u32,
                        ..Default::default()
                    };
                    if GetWindowPlacement(h, &mut placement) == 0 {
                        return Err(err("Read normal placement"));
                    }
                    placement.showCmd = SW_SHOWNOACTIVATE as u32;
                    placement.flags = WPF_ASYNCWINDOWPLACEMENT;
                    if SetWindowPlacement(h, &placement) == 0 {
                        return Err(err("Restore before parking"));
                    }
                    // Queued placement and move target the same window thread. Use normal
                    // dimensions because an asynchronous restore may not have completed yet.
                    r.right = r.left
                        + (placement.rcNormalPosition.right - placement.rcNormalPosition.left)
                            .max(1);
                    r.bottom = r.top
                        + (placement.rcNormalPosition.bottom - placement.rcNormalPosition.top)
                            .max(1);
                }
                let x = GetSystemMetrics(SM_XVIRTUALSCREEN)
                    .saturating_sub(r.right - r.left)
                    .saturating_sub(100);
                if SetWindowPos(
                    h,
                    null_mut(),
                    x,
                    r.top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
                ) == 0
                {
                    return Err(err("Move aside"));
                }
            }
            2 => {
                if ShowWindowAsync(h, SW_MINIMIZE) == 0 {
                    return Err(err("Minimize"));
                }
            }
            3 => {
                if ShowWindowAsync(h, SW_HIDE) == 0 {
                    return Err(err("Hide"));
                }
            }
            _ => return Err("Choose an experimental placement mode".into()),
        }
    }
    Ok(())
}

pub struct Thumbnail(pub isize);
impl Thumbnail {
    pub fn register(destination: HWND, source: HWND) -> Result<Self, String> {
        let mut handle = 0;
        let hr = unsafe { DwmRegisterThumbnail(destination, source, &mut handle) };
        if hr < 0 {
            Err(format!("DWM thumbnail unavailable: HRESULT {hr:#x}"))
        } else {
            Ok(Self(handle))
        }
    }
    pub fn layout(&self, area: [i32; 4]) {
        let mut size = SIZE::default();
        unsafe {
            DwmQueryThumbnailSourceSize(self.0, &mut size);
        }
        let r = crate::model::fit_aspect((size.cx, size.cy), area);
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
            rcDestination: RECT {
                left: r[0],
                top: r[1],
                right: r[2],
                bottom: r[3],
            },
            opacity: 255,
            fVisible: 1,
            ..Default::default()
        };
        unsafe {
            DwmUpdateThumbnailProperties(self.0, &p);
        }
    }
}
impl Drop for Thumbnail {
    fn drop(&mut self) {
        unsafe {
            DwmUnregisterThumbnail(self.0);
        }
    }
}
