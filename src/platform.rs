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
/// Shared resource icon; LoadIcon returns a shared handle that must not be destroyed.
pub fn app_icon() -> HICON {
    unsafe {
        LoadIconW(
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
            std::ptr::without_provenance(1),
        )
    }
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
/// Shared image identity for app grouping and enrollment exclusions.
pub fn process_image(pid: u32) -> Option<String> {
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        return None;
    }
    let p = Handle(raw);
    let mut text = vec![0u16; 32768];
    let mut count = text.len() as u32;
    if unsafe { QueryFullProcessImageNameW(p.0, 0, text.as_mut_ptr(), &mut count) } == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&text[..count as usize]))
}
/// Stable application identity; unlike process_image this is not a filesystem path.
pub fn process_app_key(pid: u32) -> Option<String> {
    process_image(pid).map(|image| crate::app_identity::for_process(pid, &image))
}
pub fn title(h: HWND) -> String {
    let mut text = vec![0u16; (unsafe { GetWindowTextLengthW(h) }.max(0) as usize + 1).max(512)];
    let n = unsafe { GetWindowTextW(h, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}

#[derive(Clone)]
pub struct Candidate {
    pub handle: u64,
    pub title: String,
}
pub fn exclusion_reason(h: HWND) -> Option<&'static str> {
    let mut class = [0u16; 256];
    let n = unsafe { GetClassNameW(h, class.as_mut_ptr(), class.len() as i32) };
    let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
    crate::window_exclusions::reason(process_image(pid(h)).as_deref(), &class)
}
pub fn candidate(h: HWND) -> Option<Candidate> {
    unsafe {
        if IsWindow(h) == 0
            || IsWindowVisible(h) == 0
            || GetAncestor(h, GA_ROOT) != h
            || !GetWindow(h, GW_OWNER).is_null()
            || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0
            || pid(h) == GetCurrentProcessId()
            || h == GetShellWindow()
            || h == GetDesktopWindow()
        {
            return None;
        }
        if exclusion_reason(h).is_some() {
            return None;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as _, 4);
        let title = title(h);
        (cloaked == 0 && !title.trim().is_empty()).then_some(Candidate {
            handle: h as u64,
            title,
        })
    }
}
pub fn windows() -> Vec<Candidate> {
    unsafe extern "system" fn collect(h: HWND, data: LPARAM) -> i32 {
        if let Some(candidate) = candidate(h) {
            (*(data as *mut Vec<Candidate>)).push(candidate);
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
    pub bounds: RECT,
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
                bounds: info.monitorInfo.rcMonitor,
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

fn work_offset(monitor: HMONITOR) -> Result<[i32; 2], String> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return Err(err("Read window work area"));
    }
    Ok([
        info.rcWork.left - info.rcMonitor.left,
        info.rcWork.top - info.rcMonitor.top,
    ])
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
    let offset = work_offset(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) })?;
    if unsafe { SetPropW(h, wide(property).as_ptr(), 1usize as HANDLE) } == 0 {
        return Err(err(
            "Cannot mark window (elevated/protected apps are unsupported)",
        ));
    }
    let frame = if unsafe { IsIconic(h) } == 0 {
        let mut bounds = RECT::default();
        if unsafe { GetWindowRect(h, &mut bounds) } != 0 {
            Some([bounds.left, bounds.top, bounds.right, bounds.bottom])
        } else {
            None
        }
    } else {
        None
    };
    let r = placement.rcNormalPosition;
    let normal_screen = [
        r.left + offset[0],
        r.top + offset[1],
        r.right + offset[0],
        r.bottom + offset[1],
    ];
    let region = frame.and_then(|outer| capture_region(h, normal_screen, outer, placement.showCmd));
    Ok(SavedWindow {
        region,
        hwnd: h as u64,
        pid,
        process_created: created,
        property: property.into(),
        flags: placement.flags,
        show: placement.showCmd,
        min: [placement.ptMinPosition.x, placement.ptMinPosition.y],
        max: [placement.ptMaxPosition.x, placement.ptMaxPosition.y],
        normal: [r.left, r.top, r.right, r.bottom],
        frame,
        normal_screen: Some([
            r.left + offset[0],
            r.top + offset[1],
            r.right + offset[0],
            r.bottom + offset[1],
        ]),
    })
}

/// Geometry captured before minimize, including the OS normal rectangle used to recognize a snap.
pub fn capture_region(
    h: HWND,
    normal_screen: [i32; 4],
    outer: [i32; 4],
    show: u32,
) -> Option<crate::adaptive_layout::Region> {
    if show == SW_SHOWMAXIMIZED as u32 {
        return None;
    }
    unsafe {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return None;
        }
        let mut visible = RECT::default();
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut visible as *mut _ as _,
            size_of::<RECT>() as u32,
        ) < 0
        {
            visible = RECT {
                left: outer[0],
                top: outer[1],
                right: outer[2],
                bottom: outer[3],
            };
        }
        crate::adaptive_layout::Region::detect(
            normal_screen,
            outer,
            [visible.left, visible.top, visible.right, visible.bottom],
            [
                info.rcWork.left,
                info.rcWork.top,
                info.rcWork.right,
                info.rcWork.bottom,
            ],
            [
                info.rcMonitor.left,
                info.rcMonitor.top,
                info.rcMonitor.right,
                info.rcMonitor.bottom,
            ],
            (6. * GetDpiForWindow(h).max(96) as f64 / 96.).round() as i32,
        )
    }
}
pub fn work_area(monitor: HMONITOR) -> Option<[i32; 4]> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then_some([
        info.rcWork.left,
        info.rcWork.top,
        info.rcWork.right,
        info.rcWork.bottom,
    ])
}
fn region_work(region: &crate::adaptive_layout::Region) -> Option<[i32; 4]> {
    let r = region.monitor;
    let rect = RECT {
        left: r[0],
        top: r[1],
        right: r[2],
        bottom: r[3],
    };
    work_area(unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) })
}
/// Upgrade older saved geometry using the source's current invisible-frame margins.
/// It never moves a source and declines geometry that does not resemble a native snap.
pub fn infer_saved_region(
    saved: &SavedWindow,
    monitor: HMONITOR,
) -> Option<crate::adaptive_layout::Region> {
    if let Some(region) = &saved.region {
        return Some(region.clone());
    }
    if saved.show == SW_SHOWMAXIMIZED as u32 {
        return None;
    }
    let frame = saved.frame?;
    let normal = saved.normal_screen?;
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    let rect = RECT {
        left: frame[0],
        top: frame[1],
        right: frame[2],
        bottom: frame[3],
    };
    if unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) } != monitor {
        return None;
    }
    let mut visible = frame;
    if same_window(saved) {
        unsafe {
            let mut current = RECT::default();
            let mut dwm = RECT::default();
            if GetWindowRect(hwnd(saved.hwnd), &mut current) != 0
                && DwmGetWindowAttribute(
                    hwnd(saved.hwnd),
                    DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                    &mut dwm as *mut _ as _,
                    size_of::<RECT>() as u32,
                ) >= 0
            {
                let outer = [current.left, current.top, current.right, current.bottom];
                let inner = [dwm.left, dwm.top, dwm.right, dwm.bottom];
                for i in 0..4 {
                    visible[i] += (inner[i] - outer[i]).clamp(-32, 32);
                }
            }
        }
    }
    crate::adaptive_layout::Region::detect(
        normal,
        frame,
        visible,
        [
            info.rcWork.left,
            info.rcWork.top,
            info.rcWork.right,
            info.rcWork.bottom,
        ],
        [
            info.rcMonitor.left,
            info.rcMonitor.top,
            info.rcMonitor.right,
            info.rcMonitor.bottom,
        ],
        14,
    )
}
pub fn region_matches(region: &crate::adaptive_layout::Region, frame: [i32; 4]) -> bool {
    region_work(region).is_some_and(|work| region.matches(frame, work, 2))
}
pub fn resolved_layout(saved: &SavedWindow) -> SavedWindow {
    let mut result = saved.clone();
    if saved.show != SW_SHOWMAXIMIZED as u32 {
        if let Some(frame) = saved.region.as_ref().and_then(|r| r.frame(region_work(r)?)) {
            result.frame = Some(frame);
        }
    }
    result
}
/// A programmatic restore can clear native snap metadata. Retain our region only
/// while the source still occupies the expected rectangle; a user move clears it.
pub fn working_snapshot(
    h: HWND,
    property: &str,
    previous: Option<&SavedWindow>,
) -> Result<SavedWindow, String> {
    let mut saved = snapshot(h, property)?;
    if saved.show != SW_SHOWMAXIMIZED as u32 {
        if let Some(region) = previous
            .filter(|p| {
                p.hwnd == saved.hwnd
                    && p.pid == saved.pid
                    && p.process_created == saved.process_created
            })
            .and_then(|p| p.region.as_ref())
            .filter(|r| {
                saved
                    .frame
                    .is_some_and(|f| region_work(r).is_some_and(|w| r.matches(f, w, 2)))
            })
        {
            saved.region = Some(region.clone());
        }
    }
    Ok(saved)
}
/// Reflow only an identity-checked shown source, without activating or raising it.
pub fn reflow_shown(
    saved: &SavedWindow,
    before: [i32; 4],
    after: [i32; 4],
) -> Result<SavedWindow, String> {
    if !same_window(saved) {
        return Err("Managed source closed or changed identity".into());
    }
    let h = hwnd(saved.hwnd);
    if unsafe { IsIconic(h) } != 0 {
        return Ok(saved.clone());
    }
    if saved.show == SW_SHOWMAXIMIZED as u32 {
        let mut resolved = saved.clone();
        if unsafe { IsZoomed(h) } != 0 {
            if let Some(frame) = saved.frame {
                let target = std::array::from_fn(|i| {
                    after[i].saturating_add(frame[i].saturating_sub(before[i]))
                });
                if unsafe {
                    SetWindowPos(
                        h,
                        null_mut(),
                        target[0],
                        target[1],
                        target[2] - target[0],
                        target[3] - target[1],
                        SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                    )
                } == 0
                {
                    return Err(err("Recalculate maximized layout"));
                }
                resolved.frame = Some(target);
            }
        }
        return Ok(resolved);
    }
    let resolved = resolved_layout(saved);
    if saved.region.is_some() {
        if let Some(frame) = resolved.frame {
            if unsafe {
                SetWindowPos(
                    h,
                    null_mut(),
                    frame[0],
                    frame[1],
                    frame[2] - frame[0],
                    frame[3] - frame[1],
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                )
            } == 0
            {
                return Err(err("Recalculate snapped layout"));
            }
        }
    }
    Ok(resolved)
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

/// Normal cleanup respects an app hiding its own window (for example close-to-tray).
/// Restore the working placement without showing it; crash recovery still uses restore.
pub fn restore_working(saved: &SavedWindow) -> Result<(), String> {
    if !same_window(saved) {
        return Ok(());
    }
    if app_hidden(hwnd(saved.hwnd)) {
        // A tray-hidden on-screen window needs no native placement message at all.
        // Reapplying placement can make frameworks recreate their closed surface.
        let mut bounds = RECT::default();
        let on_screen = unsafe {
            GetWindowRect(hwnd(saved.hwnd), &mut bounds) != 0
                && !MonitorFromRect(&bounds, MONITOR_DEFAULTTONULL).is_null()
        };
        if on_screen {
            unsafe {
                RemovePropW(hwnd(saved.hwnd), wide(&saved.property).as_ptr());
            }
            return Ok(());
        }
        // A source hidden while parked must regain recoverable geometry, still hidden.
        let mut working = saved.clone();
        working.show = SW_HIDE as u32;
        return restore(&working);
    }
    restore(saved)
}
/// App cloaking is distinct from shell/virtual-desktop cloaking, which stays managed.
pub fn app_hidden(h: HWND) -> bool {
    unsafe {
        let mut cloaked = 0u32;
        let flags =
            (DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as _, 4) == 0)
                .then_some(cloaked);
        app_hidden_state(IsWindowVisible(h) != 0, flags)
    }
}

fn app_hidden_state(visible: bool, cloaked: Option<u32>) -> bool {
    !visible || cloaked.is_some_and(|flags| flags & DWM_CLOAKED_APP != 0)
}

/// Restore placement while retaining the recovery identity and journal entry.
pub fn reveal(saved: &SavedWindow) -> Result<(), String> {
    reveal_placement(saved, false)
}

/// Managed activation re-maximizes against the current work area. The original
/// journal restore path continues to use reveal without this adjustment.
pub fn reveal_for_activation(saved: &SavedWindow) -> Result<(), String> {
    if app_hidden(hwnd(saved.hwnd)) {
        return Err("The app hid this window. Reopen it from the app or its tray icon.".into());
    }
    reveal_placement(&resolved_layout(saved), true)
}

fn reveal_placement(saved: &SavedWindow, refresh_maximized: bool) -> Result<(), String> {
    if !same_window(saved) {
        return Err("Managed source closed or changed identity".into());
    }
    let h = hwnd(saved.hwnd);
    let r = if let Some(screen) = crate::model::restoration_screen(saved) {
        let rect = RECT {
            left: screen[0],
            top: screen[1],
            right: screen[2],
            bottom: screen[3],
        };
        let offset = work_offset(unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) })?;
        [
            screen[0] - offset[0],
            screen[1] - offset[1],
            screen[2] - offset[0],
            screen[3] - offset[1],
        ]
    } else {
        saved.normal
    };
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
    let placements = if refresh_maximized {
        activation_placements(p)
    } else {
        vec![p]
    };
    for placement in placements {
        if unsafe { SetWindowPlacement(h, &placement) } == 0 {
            return Err(err("Restore window"));
        }
    }
    Ok(())
}

/// A managed window may remain shown behind an unmanaged app during a resize.
/// Refresh on deliberate focus too, so that path cannot reuse stale max bounds.
pub fn refresh_maximized(h: HWND) -> Result<(), String> {
    unsafe {
        if IsZoomed(h) == 0 {
            return Ok(());
        }
        let mut current = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(h, &mut current) == 0 {
            return Err(err("Read maximized placement"));
        }
        current.flags |= WPF_ASYNCWINDOWPLACEMENT;
        for placement in activation_placements(current) {
            if SetWindowPlacement(h, &placement) == 0 {
                return Err(err("Refresh maximized work area"));
            }
        }
    }
    Ok(())
}

/// Read actual settled bounds without moving or focusing the source.
pub struct ActivationObservation {
    pub maximized: bool,
    pub interacting: bool,
    pub correction: Option<[i32; 4]>,
    pub details: String,
}
pub fn activation_observation(h: HWND) -> Result<ActivationObservation, String> {
    unsafe {
        let maximized = IsZoomed(h) != 0;
        let mut gui = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let thread = GetWindowThreadProcessId(h, null_mut());
        let interacting =
            GetGUIThreadInfo(thread, &mut gui) != 0 && gui.flags & GUI_INMOVESIZE != 0;
        if !maximized || IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
            return Ok(ActivationObservation {
                maximized: false,
                interacting,
                correction: None,
                details: format!("maximized={maximized}, iconic={}", IsIconic(h) != 0),
            });
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r) == 0 {
            return Err(err("Read activated window bounds"));
        }
        let outer = [r.left, r.top, r.right, r.bottom];
        let mut visible = RECT::default();
        // DWM frame bounds exclude invisible resize borders. If unavailable, do
        // not guess margins and risk shrinking a correctly maximized application.
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut visible as *mut _ as _,
            size_of::<RECT>() as u32,
        ) < 0
        {
            return Err("Activated window has no DWM frame bounds".into());
        }
        let visible = [visible.left, visible.top, visible.right, visible.bottom];
        let work = work_area(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST))
            .ok_or("Activated window monitor is unavailable")?;
        Ok(ActivationObservation {
            maximized: true,
            interacting,
            correction: crate::activation_bounds::correction(outer, visible, work),
            details: format!(
                "outer={outer:?}; visible={visible:?}; work={work:?}; dpi={}",
                GetDpiForWindow(h)
            ),
        })
    }
}

/// Correct only the outer frame; do not restore/maximize again or change focus,
/// z-order, normal placement, custom-group membership, or recovery baseline.
pub fn fit_activated_maximized(h: HWND, target: [i32; 4]) -> Result<(), String> {
    unsafe {
        if IsZoomed(h) == 0 || IsIconic(h) != 0 {
            return Ok(());
        }
        if SetWindowPos(
            h,
            null_mut(),
            target[0],
            target[1],
            target[2].saturating_sub(target[0]),
            target[3].saturating_sub(target[1]),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        ) == 0
        {
            return Err(err("Fit activated maximized window to work area"));
        }
    }
    Ok(())
}

fn activation_placements(mut placement: WINDOWPLACEMENT) -> Vec<WINDOWPLACEMENT> {
    if placement.showCmd != SW_SHOWMAXIMIZED as u32 {
        return vec![placement];
    }
    // Parking uses a normal off-screen window with its former maximized size.
    // Restore its normal rectangle on the saved monitor first, then maximize
    // anew so Windows/app WM_GETMINMAXINFO uses today's appbar work area.
    placement.ptMaxPosition = POINT { x: -1, y: -1 };
    placement.flags &= !WPF_RESTORETOMAXIMIZED;
    let mut normal = placement;
    normal.showCmd = SW_SHOWNOACTIVATE as u32;
    vec![normal, placement]
}

/// Queue restoration only; the UI confirms geometry before off-screen movement.
pub fn normalize_for_parking(h: HWND) -> Result<(), String> {
    unsafe {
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
    }
    Ok(())
}
pub fn parking_observation(
    h: HWND,
    target: Option<crate::parking::Target>,
) -> Result<(bool, bool, [i32; 4]), String> {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r) == 0 {
            return Err(err("Observe parking bounds"));
        }
        let normal = IsWindowVisible(h) != 0
            && IsIconic(h) == 0
            && IsZoomed(h) == 0
            && r.right > r.left
            && r.bottom > r.top;
        let offscreen =
            target.is_some_and(|target| target.contains([r.left, r.top, r.right, r.bottom]));
        Ok((normal, offscreen, [r.left, r.top, r.right, r.bottom]))
    }
}
/// Preserve the requested displayed outer size, including maximized/snap frames.
pub fn park_at_size(h: HWND, desired: Option<[i32; 4]>) -> Result<crate::parking::Target, String> {
    unsafe {
        let mut current = RECT::default();
        if GetWindowRect(h, &mut current) == 0 {
            return Err(err("Read parking bounds"));
        }
        let mut frame =
            desired.unwrap_or([current.left, current.top, current.right, current.bottom]);
        if IsIconic(h) != 0 && desired.is_none() {
            let mut p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if GetWindowPlacement(h, &mut p) == 0 {
                return Err(err("Read restored parking bounds"));
            }
            let offset = work_offset(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST))?;
            frame = [
                p.rcNormalPosition.left + offset[0],
                p.rcNormalPosition.top + offset[1],
                p.rcNormalPosition.right + offset[0],
                p.rcNormalPosition.bottom + offset[1],
            ];
        }
        if IsZoomed(h) != 0 || IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
            normalize_for_parking(h)?;
        }
        let width = frame[2].saturating_sub(frame[0]);
        let height = frame[3].saturating_sub(frame[1]);
        if width <= 0 || height <= 0 {
            return Err("Cannot park invalid window dimensions".into());
        }
        // A DPI-unaware source can report 96 DPI on a scaled monitor.
        let bounds = RECT {
            left: frame[0],
            top: frame[1],
            right: frame[2],
            bottom: frame[3],
        };
        let mut dpi_x = 96;
        let mut dpi_y = 96;
        let monitor = MonitorFromRect(&bounds, MONITOR_DEFAULTTONEAREST);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) < 0 {
            dpi_x = 96;
            dpi_y = 96;
        }
        let target = crate::parking::Target::new(
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetDpiForWindow(h),
            dpi_x.max(dpi_y),
        );
        let x = target.x(width);
        if SetWindowPos(
            h,
            null_mut(),
            x,
            frame[1],
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        ) == 0
        {
            return Err(err("Park at displayed size"));
        }
        Ok(target)
    }
}
/// Correct translation using the app's actual settled width, without resizing it.
pub fn correct_parking(h: HWND, target: crate::parking::Target) -> Result<(), String> {
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(h, &mut rect) == 0 {
            return Err(err("Read final parking bounds"));
        }
        let width = rect.right.saturating_sub(rect.left);
        if width <= 0 || rect.bottom <= rect.top {
            return Err("Invalid final parking bounds".into());
        }
        if SetWindowPos(
            h,
            null_mut(),
            target.x(width),
            rect.top,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        ) == 0
        {
            return Err(err("Correct final parking position"));
        }
    }
    Ok(())
}
pub fn change(h: HWND, mode: usize) -> Result<(), String> {
    unsafe {
        match mode {
            1 => return park_at_size(h, None).map(|_| ()),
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
    pub fn layout_clipped(&self, area: [i32; 4], clip: [i32; 4]) {
        let mut size = SIZE::default();
        unsafe {
            DwmQueryThumbnailSourceSize(self.0, &mut size);
        }
        let r = crate::model::fit_aspect((size.cx, size.cy), area);
        let c = [
            r[0].max(clip[0]),
            r[1].max(clip[1]),
            r[2].min(clip[2]),
            r[3].min(clip[3]),
        ];
        let visible = area[3] > area[1] && c[2] > c[0] && c[3] > c[1];
        let mut props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE,
            fVisible: visible.into(),
            ..Default::default()
        };
        if visible {
            let source = |n: i32, start: i32, extent: i32, pixels: i32| {
                ((n - start) as i64 * pixels.max(1) as i64 / extent.max(1) as i64) as i32
            };
            props.dwFlags |= DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY;
            props.rcDestination = RECT {
                left: c[0],
                top: c[1],
                right: c[2],
                bottom: c[3],
            };
            props.rcSource = RECT {
                left: source(c[0], r[0], r[2] - r[0], size.cx),
                top: source(c[1], r[1], r[3] - r[1], size.cy),
                right: source(c[2], r[0], r[2] - r[0], size.cx),
                bottom: source(c[3], r[1], r[3] - r[1], size.cy),
            };
            props.opacity = 255;
        }
        unsafe {
            DwmUpdateThumbnailProperties(self.0, &props);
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

#[cfg(test)]
mod activation_tests {
    use super::*;
    #[test]
    fn native_maximized_frame_correction_preserves_normal_placement_and_does_not_focus() {
        unsafe {
            // No WS_VISIBLE: this fixture cannot cover or manipulate the user's windows.
            let h = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                windows_sys::core::w!("activation-bounds-fixture"),
                WS_OVERLAPPEDWINDOW | WS_MAXIMIZE,
                200,
                180,
                640,
                480,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!h.is_null());
            let foreground = GetForegroundWindow();
            let mut before = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            assert_ne!(GetWindowPlacement(h, &mut before), 0);
            assert_ne!(IsZoomed(h), 0);
            fit_activated_maximized(h, [300, 100, 1300, 800]).unwrap();
            let mut actual = RECT::default();
            assert_ne!(GetWindowRect(h, &mut actual), 0);
            let mut after = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            assert_ne!(GetWindowPlacement(h, &mut after), 0);
            let rect = |r: RECT| [r.left, r.top, r.right, r.bottom];
            assert_eq!(rect(actual), [300, 100, 1300, 800]);
            assert_eq!(rect(after.rcNormalPosition), rect(before.rcNormalPosition));
            assert_ne!(IsZoomed(h), 0);
            assert_eq!(GetForegroundWindow(), foreground);
            DestroyWindow(h);
        }
    }

    #[test]
    fn maximized_activation_recalculates_after_restoring_normal_monitor_geometry() {
        let original = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            flags: WPF_ASYNCWINDOWPLACEMENT | WPF_RESTORETOMAXIMIZED,
            showCmd: SW_SHOWMAXIMIZED as u32,
            ptMaxPosition: POINT { x: 252, y: -8 },
            rcNormalPosition: RECT {
                left: -1800,
                top: 100,
                right: -1000,
                bottom: 700,
            },
            ..Default::default()
        };
        let steps = activation_placements(original);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].showCmd, SW_SHOWNOACTIVATE as u32);
        assert_eq!(steps[1].showCmd, SW_SHOWMAXIMIZED as u32);
        for step in steps {
            assert_eq!([step.ptMaxPosition.x, step.ptMaxPosition.y], [-1, -1]);
            assert_eq!(step.flags & WPF_RESTORETOMAXIMIZED, 0);
            assert_ne!(step.flags & WPF_ASYNCWINDOWPLACEMENT, 0);
            assert_eq!(
                [
                    step.rcNormalPosition.left,
                    step.rcNormalPosition.top,
                    step.rcNormalPosition.right,
                    step.rcNormalPosition.bottom
                ],
                [-1800, 100, -1000, 700]
            );
        }
        assert_eq!(original.ptMaxPosition.x, 252);
        assert_eq!(original.showCmd, SW_SHOWMAXIMIZED as u32);
    }
    #[test]
    fn normal_and_snapped_activation_remain_single_step() {
        for show in [SW_SHOWNORMAL, SW_SHOWNOACTIVATE] {
            let original = WINDOWPLACEMENT {
                showCmd: show as u32,
                ptMaxPosition: POINT { x: 200, y: 20 },
                ..Default::default()
            };
            let steps = activation_placements(original);
            assert_eq!(steps.len(), 1);
            assert_eq!(steps[0].showCmd, show as u32);
            assert_eq!(steps[0].ptMaxPosition.x, 200);
        }
    }
}

#[cfg(test)]
mod hidden_lifecycle_tests {
    use super::*;
    #[test]
    fn hidden_app_cleanup_keeps_it_hidden_and_activation_does_not_resurrect_it() {
        unsafe {
            let h = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("Private tray fixture").as_ptr(),
                WS_OVERLAPPEDWINDOW,
                50,
                50,
                400,
                250,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            );
            assert!(!h.is_null());
            let mut saved = snapshot(h, "StageManagerPrototype.HiddenFixture").unwrap();
            saved.show = SW_SHOWNORMAL as u32;
            let group_marker = wide("StageManagerPrototype.Workspace.HiddenFixture");
            assert_ne!(SetPropW(h, group_marker.as_ptr(), 1usize as HANDLE), 0);
            assert!(same_window(&saved));
            assert_eq!(IsWindowVisible(h), 0);
            assert!(reveal_for_activation(&saved).is_err());
            assert_eq!(IsWindowVisible(h), 0);
            assert!(same_window(&saved));
            restore_working(&saved).unwrap();
            assert_eq!(IsWindowVisible(h), 0);
            assert!(!same_window(&saved));
            assert_eq!(GetPropW(h, group_marker.as_ptr()) as usize, 1);
            DestroyWindow(h);
        }
    }
}

#[cfg(test)]
mod tray_exit_tests {
    use super::*;
    #[test]
    fn shell_virtual_desktop_cloaking_is_not_app_close_to_tray() {
        assert!(app_hidden_state(false, None));
        assert!(app_hidden_state(true, Some(DWM_CLOAKED_APP)));
        assert!(!app_hidden_state(true, Some(DWM_CLOAKED_SHELL)));
        assert!(!app_hidden_state(true, Some(DWM_CLOAKED_INHERITED)));
        assert!(!app_hidden_state(true, None));
    }
    unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if msg == WM_NCCREATE {
            SetWindowLongPtrW(
                h,
                GWLP_USERDATA,
                (*(l as *const CREATESTRUCTW)).lpCreateParams as isize,
            );
        }
        let count = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut u32;
        if msg == WM_WINDOWPOSCHANGING && !count.is_null() {
            *count += 1;
        }
        DefWindowProcW(h, msg, w, l)
    }
    #[test]
    fn normal_cleanup_does_not_send_placement_messages_to_an_already_hidden_on_screen_window() {
        unsafe {
            let class = wide("SideStage.TrayExitFixture");
            let module =
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: module,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            assert!(RegisterClassW(&wc) != 0 || GetLastError() == ERROR_CLASS_ALREADY_EXISTS);
            let mut changes = 0u32;
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                WS_OVERLAPPEDWINDOW,
                50,
                50,
                400,
                250,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                module,
                &mut changes as *mut _ as _,
            );
            assert!(!h.is_null());
            let mut saved = snapshot(h, "StageManagerPrototype.TrayExitFixture").unwrap();
            saved.show = SW_SHOWNORMAL as u32;
            let before = changes;
            restore_working(&saved).unwrap();
            assert_eq!(changes, before);
            assert_eq!(IsWindowVisible(h), 0);
            assert!(!same_window(&saved));
            DestroyWindow(h);
        }
    }
}

#[cfg(test)]
mod hidden_parked_exit_tests {
    use super::*;
    #[test]
    fn hidden_off_screen_source_regains_on_screen_geometry_without_being_shown() {
        unsafe {
            let h = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                std::ptr::null(),
                WS_OVERLAPPEDWINDOW,
                70,
                70,
                400,
                250,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            );
            assert!(!h.is_null());
            let mut saved = snapshot(h, "StageManagerPrototype.HiddenParkedExitFixture").unwrap();
            saved.show = SW_SHOWNORMAL as u32;
            assert_ne!(
                SetWindowPos(
                    h,
                    std::ptr::null_mut(),
                    -100000,
                    -100000,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
                ),
                0
            );
            let mut bounds = RECT::default();
            GetWindowRect(h, &mut bounds);
            assert!(MonitorFromRect(&bounds, MONITOR_DEFAULTTONULL).is_null());
            restore_working(&saved).unwrap();
            assert_eq!(IsWindowVisible(h), 0);
            GetWindowRect(h, &mut bounds);
            assert!(!MonitorFromRect(&bounds, MONITOR_DEFAULTTONULL).is_null());
            assert!(!same_window(&saved));
            DestroyWindow(h);
        }
    }
}
