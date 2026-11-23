//! Native visual background editor. Modal calls hold no sidebar state borrow.
use crate::{
    panel_background::Background,
    platform::{self, wide},
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
const TBM_GETPOS: u32 = WM_USER;
const HEX: usize = 10;
const OPACITY: usize = 11;
const PICK: usize = 12;
const SAVE: usize = 13;
const REMOVE: usize = 14;
const SATURATION: usize = 15;
const START_SAMPLE: u32 = WM_APP + 20;
struct State {
    current: Background,
    new: Background,
    swatches: Vec<Background>,
    done: Option<bool>,
    dragging: bool,
    position: (f64, f64),
    saturation: f64,
    palette_saturation: f64,
    syncing: bool,
    selected: Option<usize>,
    font: HFONT,
    palette_pixels: Vec<u32>,
    palette_size: (i32, i32),
}
// Native modal ownership is restored on every exit, before the dialog dies.
struct ModalOwner {
    window: HWND,
    restore: bool,
}
impl ModalOwner {
    unsafe fn new(window: HWND) -> Self {
        let restore = IsWindowEnabled(window) != 0;
        EnableWindow(window, 0);
        Self { window, restore }
    }
    unsafe fn restore(&mut self) {
        if self.restore && IsWindow(self.window) != 0 {
            EnableWindow(self.window, 1);
        }
        self.restore = false;
    }
}
impl Drop for ModalOwner {
    fn drop(&mut self) {
        unsafe {
            self.restore();
        }
    }
}
pub struct Answer {
    pub background: Background,
    pub swatches: Vec<Background>,
}

/// Hue horizontally; lightness vertically (white through vivid color to black).
fn palette(x: f64, y: f64) -> u32 {
    let hue = x.clamp(0., 1.) * 6.;
    let t = 1. - ((hue % 2.) - 1.).abs();
    let (r, g, b) = match hue as u32 {
        0 => (1., t, 0.),
        1 => (t, 1., 0.),
        2 => (0., 1., t),
        3 => (0., t, 1.),
        4 => (t, 0., 1.),
        _ => (1., 0., t),
    };
    let channel = |v: f64| -> u32 {
        let y = y.clamp(0., 1.);
        ((if y <= 0.5 {
            1. - 2. * y * (1. - v)
        } else {
            v * 2. * (1. - y)
        }) * 255.)
            .round() as u32
    };
    (channel(r) << 16) | (channel(g) << 8) | channel(b)
}
fn palette_saturated(x: f64, y: f64, saturation: f64) -> u32 {
    let vivid = palette(x, y);
    let gray = 1. - y.clamp(0., 1.);
    let channel = |shift: u32| -> u32 {
        ((gray + saturation * (((vivid >> shift) & 255) as f64 / 255. - gray)) * 255.)
            .round()
            .clamp(0., 255.) as u32
    };
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}
fn color_location(color: u32) -> ((f64, f64), f64) {
    let r = ((color >> 16) & 255) as f64 / 255.;
    let g = ((color >> 8) & 255) as f64 / 255.;
    let b = (color & 255) as f64 / 255.;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let light = (max + min) / 2.;
    if delta == 0. {
        return ((0., 1. - light), 0.);
    }
    let hue = if max == r {
        ((g - b) / delta).rem_euclid(6.)
    } else if max == g {
        (b - r) / delta + 2.
    } else {
        (r - g) / delta + 4.
    };
    (
        (hue / 6., 1. - light),
        delta / (1. - (2. * light - 1.).abs()),
    )
}
fn palette_pixels(width: i32, height: i32, saturation: f64) -> Vec<u32> {
    (0..height)
        .flat_map(|y| {
            (0..width).map(move |x| {
                palette_saturated(
                    x as f64 / (width - 1).max(1) as f64,
                    y as f64 / (height - 1).max(1) as f64,
                    saturation,
                )
            })
        })
        .collect()
}
unsafe fn unit(h: HWND, v: i32) -> i32 {
    (v as f64 * GetDpiForWindow(h).max(96) as f64 / 96.).round() as i32
}
unsafe fn rect(h: HWND, x: i32, y: i32, w: i32, height: i32) -> RECT {
    RECT {
        left: unit(h, x),
        top: unit(h, y),
        right: unit(h, x + w),
        bottom: unit(h, y + height),
    }
}
unsafe fn fill(dc: HDC, r: RECT, c: u32) {
    let brush = CreateSolidBrush(c);
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}
unsafe fn swatch(dc: HDC, r: RECT, b: Background) {
    let alpha = b.opacity as u32;
    for y in (r.top..r.bottom).step_by(8) {
        for x in (r.left..r.right).step_by(8) {
            let base = if ((x - r.left) / 8 + (y - r.top) / 8) % 2 == 0 {
                224
            } else {
                160
            };
            let ch = |shift: u32| {
                ((((b.color >> shift) & 255u32) * alpha + base * (100 - alpha)) / 100) as u8
            };
            fill(
                dc,
                RECT {
                    left: x,
                    top: y,
                    right: (x + 8).min(r.right),
                    bottom: (y + 8).min(r.bottom),
                },
                (ch(16) as u32) | ((ch(8) as u32) << 8) | ((ch(0) as u32) << 16),
            );
        }
    }
    FrameRect(dc, &r, GetSysColorBrush(COLOR_WINDOWTEXT));
}
unsafe fn set_text(h: HWND, text: &str) {
    let expected = wide(text);
    let mut current = vec![0u16; GetWindowTextLengthW(h).max(0) as usize + 1];
    GetWindowTextW(h, current.as_mut_ptr(), current.len() as i32);
    if current != expected {
        SetWindowTextW(h, expected.as_ptr());
    }
}
unsafe fn sync(h: HWND, s: &mut State) {
    s.syncing = true;
    set_text(GetDlgItem(h, HEX as i32), &s.new.hex());
    let slider = GetDlgItem(h, OPACITY as i32);
    if SendMessageW(slider, TBM_GETPOS, 0, 0) != s.new.opacity as isize {
        SendMessageW(slider, TBM_SETPOS, 1, s.new.opacity as isize);
    }
    set_text(GetDlgItem(h, 20), &format!("Opacity: {}%", s.new.opacity));
    EnableWindow(GetDlgItem(h, IDOK), 1);
    EnableWindow(
        GetDlgItem(h, SAVE as i32),
        (!s.swatches.contains(&s.new) && s.swatches.len() < 12) as i32,
    );
    EnableWindow(GetDlgItem(h, REMOVE as i32), s.selected.is_some() as i32);
    let saturation = GetDlgItem(h, SATURATION as i32);
    let value = (s.saturation * 100.).round() as isize;
    if SendMessageW(saturation, TBM_GETPOS, 0, 0) != value {
        SendMessageW(saturation, TBM_SETPOS, 1, value);
    }
    set_text(GetDlgItem(h, 16), &format!("Saturation: {}%", value));
    s.syncing = false;
    InvalidateRect(h, null(), 0);
}
unsafe fn layout(h: HWND) {
    for (id, x, y, w, height) in [
        (HEX, 76, 250, 150, 27),
        (OPACITY, 20, 309, 420, 32),
        (PICK, 245, 250, 195, 28),
        (SAVE, 20, 466, 195, 28),
        (REMOVE, 225, 466, 215, 28),
        (IDOK as usize, 230, 511, 100, 30),
        (IDCANCEL as usize, 340, 511, 100, 30),
        (20, 20, 284, 420, 24),
        (21, 20, 226, 420, 22),
        (16, 20, 345, 420, 22),
        (SATURATION, 20, 368, 420, 32),
        (22, 20, 405, 420, 22),
        (23, 20, 545, 420, 30),
    ] {
        MoveWindow(
            GetDlgItem(h, id as i32),
            unit(h, x),
            unit(h, y),
            unit(h, w),
            unit(h, height),
            1,
        );
    }
}
pub unsafe fn show(
    owner: HWND,
    current: Background,
    swatches: Vec<Background>,
) -> Result<Option<Answer>, String> {
    let instance = GetModuleHandleW(null());
    let class = wide("StageManagerPrototype.BackgroundPicker");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return Err(platform::err("Register color picker"));
    }
    let init = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_BAR_CLASSES,
    };
    InitCommonControlsEx(&init);
    let state = Box::new(RefCell::new(State {
        current,
        new: current,
        swatches,
        done: None,
        dragging: false,
        position: color_location(current.color).0,
        saturation: color_location(current.color).1,
        palette_saturation: -1.,
        syncing: false,
        selected: None,
        font: null_mut(),
        palette_pixels: Vec::new(),
        palette_size: (0, 0),
    }));
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(
        MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
        &mut info,
    );
    let dpi = GetDpiForWindow(owner).max(96);
    let scale = dpi as f64 / 96.;
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: (460. * scale) as i32,
        bottom: (580. * scale) as i32,
    };
    let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    AdjustWindowRectExForDpi(&mut bounds, style, 0, WS_EX_DLGMODALFRAME, dpi);
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let h = CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        class.as_ptr(),
        wide("Sidebar background").as_ptr(),
        style,
        info.rcWork.left + ((info.rcWork.right - info.rcWork.left - width) / 2).max(0),
        info.rcWork.top + ((info.rcWork.bottom - info.rcWork.top - height) / 2).max(0),
        width,
        height,
        owner,
        null_mut(),
        instance,
        &*state as *const RefCell<State> as _,
    );
    if h.is_null() {
        return Err(platform::err("Create color picker"));
    }
    let font = CreateFontW(
        -(14. * scale) as i32,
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
        CLEARTYPE_QUALITY as u32,
        0,
        wide("Segoe UI").as_ptr(),
    );
    state.borrow_mut().font = font;
    for (id, class, label, flags) in [
        (
            HEX,
            "EDIT",
            "",
            WS_BORDER | ES_AUTOHSCROLL as u32 | WS_TABSTOP,
        ),
        (OPACITY, "msctls_trackbar32", "", WS_TABSTOP | TBS_AUTOTICKS),
        (
            SATURATION,
            "msctls_trackbar32",
            "",
            WS_TABSTOP | TBS_AUTOTICKS,
        ),
        (16, "STATIC", "", 0),
        (PICK, "BUTTON", "Eyedropper…", WS_TABSTOP),
        (SAVE, "BUTTON", "Save New as swatch", WS_TABSTOP),
        (REMOVE, "BUTTON", "Remove selected swatch", WS_TABSTOP),
        (
            IDOK as usize,
            "BUTTON",
            "Apply",
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        ),
        (IDCANCEL as usize, "BUTTON", "Cancel", WS_TABSTOP),
        (20, "STATIC", "", 0),
        (21, "STATIC", "HEX (optional)", 0),
        (22, "STATIC", "Saved colors — click to reuse", 0),
        (
            23,
            "STATIC",
            "Eyedropper: click a screen pixel; Escape cancels.",
            0,
        ),
    ] {
        let child = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(label).as_ptr(),
            WS_CHILD | WS_VISIBLE | flags,
            0,
            0,
            0,
            0,
            h,
            id as HMENU,
            instance,
            null(),
        );
        SendMessageW(child, WM_SETFONT, font as usize, 1);
    }
    SendMessageW(GetDlgItem(h, OPACITY as i32), TBM_SETRANGEMAX, 0, 100);
    SendMessageW(GetDlgItem(h, SATURATION as i32), TBM_SETRANGEMAX, 0, 100);
    SendMessageW(GetDlgItem(h, HEX as i32), EM_SETLIMITTEXT, 7, 0);
    layout(h);
    sync(h, &mut state.borrow_mut());
    let enabled = IsWindowEnabled(owner) != 0;
    let mut modal_owner = ModalOwner::new(owner);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    let mut msg = MSG::default();
    let mut quit = None;
    while state.borrow().done.is_none() {
        let result = GetMessageW(&mut msg, null_mut(), 0, 0);
        if result <= 0 {
            if result == 0 {
                quit = Some(msg.wParam);
            }
            break;
        }
        if IsDialogMessageW(h, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let answer = {
        let s = state.borrow();
        (s.done == Some(true)).then(|| Answer {
            background: s.new,
            swatches: s.swatches.clone(),
        })
    };
    if GetCapture() == h {
        ReleaseCapture();
    }
    // Restore the owner before destroying the active owned window. Otherwise
    // Windows can transfer activation while the owner is still disabled.
    modal_owner.restore();
    DestroyWindow(h);
    DeleteObject(font);
    if enabled && IsWindow(owner) != 0 {
        SetForegroundWindow(owner);
    }
    if let Some(code) = quit {
        PostQuitMessage(code as i32);
    }
    Ok(answer)
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        SetWindowLongPtrW(
            h,
            GWLP_USERDATA,
            (*(l as *const CREATESTRUCTW)).lpCreateParams as isize,
        );
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        return DefWindowProcW(h, msg, w, l);
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return DefWindowProcW(h, msg, w, l);
    }
    if msg == WM_COMMAND && w & 0xffff == PICK && (w >> 16) as u32 == BN_CLICKED {
        // Start after the button's mouse-up/capture handler has fully returned.
        PostMessageW(h, START_SAMPLE, 0, 0);
        return 0;
    }
    if msg == START_SAMPLE {
        let busy = windows_sys::core::w!("StageManager.ScreenSampling");
        if !GetPropW(h, busy).is_null() {
            return 0;
        }
        SetPropW(h, busy, 1usize as HANDLE);
        ShowWindow(h, SW_HIDE);
        windows_sys::Win32::Graphics::Dwm::DwmFlush();
        let sampled = crate::screen_sampler::sample(h);
        RemovePropW(h, busy);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            match sampled {
                Ok(Some(color)) => {
                    s.new.color = color;
                    (s.position, s.saturation) = color_location(color);
                    sync(h, &mut s);
                }
                Ok(None) => {}
                Err(error) => {
                    MessageBoxW(
                        h,
                        wide(&error).as_ptr(),
                        wide("Screen picker").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                }
            }
        }
        return 0;
    }
    let Ok(mut s) = (*ptr).try_borrow_mut() else {
        return DefWindowProcW(h, msg, w, l);
    };
    match msg {
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            s.done = Some(false);
            0
        }
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            layout(h);
            0
        }
        WM_COMMAND => {
            let id = w & 0xffff;
            if id == IDCANCEL as usize {
                s.done = Some(false);
            } else if id == IDOK as usize {
                {
                    let mut text = [0u16; 32];
                    let n = GetWindowTextW(GetDlgItem(h, HEX as i32), text.as_mut_ptr(), 32);
                    if let Ok(c) =
                        Background::parse_color(&String::from_utf16_lossy(&text[..n as usize]))
                    {
                        s.new.color = c;
                        s.done = Some(true);
                    }
                }
            } else if id == HEX && (w >> 16) as u32 == EN_CHANGE && !s.syncing {
                let mut text = [0u16; 32];
                let n = GetWindowTextW(GetDlgItem(h, HEX as i32), text.as_mut_ptr(), 32);
                let valid = Background::parse_color(&String::from_utf16_lossy(&text[..n as usize]));
                EnableWindow(GetDlgItem(h, IDOK), valid.is_ok() as i32);
                if let Ok(c) = valid {
                    s.new.color = c;
                    (s.position, s.saturation) = color_location(c);
                    InvalidateRect(h, null(), 0);
                }
            } else if id == SAVE && s.swatches.len() < 12 {
                let b = s.new;
                if !s.swatches.contains(&b) {
                    s.swatches.push(b);
                    s.selected = Some(s.swatches.len() - 1);
                }
                sync(h, &mut s);
            } else if id == REMOVE {
                if let Some(i) = s.selected.take() {
                    s.swatches.remove(i);
                }
                sync(h, &mut s);
            }
            0
        }
        WM_HSCROLL => {
            if l as HWND == GetDlgItem(h, SATURATION as i32) {
                s.saturation = SendMessageW(l as HWND, TBM_GETPOS, 0, 0) as f64 / 100.;
                s.new.color = palette_saturated(s.position.0, s.position.1, s.saturation);
            } else {
                s.new.opacity = SendMessageW(GetDlgItem(h, OPACITY as i32), TBM_GETPOS, 0, 0) as u8;
            }
            sync(h, &mut s);
            0
        }
        WM_CAPTURECHANGED => {
            s.dragging = false;
            0
        }
        WM_LBUTTONUP => {
            s.dragging = false;
            if GetCapture() == h {
                ReleaseCapture();
            }
            0
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE if msg == WM_LBUTTONDOWN || w & 1 != 0 => {
            let x = (l as u16) as i16 as i32;
            let y = ((l >> 16) as u16) as i16 as i32;
            let current = rect(h, 20, 194, 205, 28);
            if msg == WM_LBUTTONDOWN
                && x >= current.left
                && x < current.right
                && y >= current.top
                && y < current.bottom
            {
                s.new = s.current;
                (s.position, s.saturation) = color_location(s.new.color);
                s.selected = None;
                sync(h, &mut s);
                return 0;
            }
            let p = rect(h, 20, 20, 420, 140);
            if (msg == WM_LBUTTONDOWN && x >= p.left && x < p.right && y >= p.top && y < p.bottom)
                || s.dragging
            {
                if msg == WM_LBUTTONDOWN {
                    s.dragging = true;
                    SetCapture(h);
                }
                s.position = (
                    ((x - p.left) as f64 / (p.right - p.left - 1) as f64).clamp(0., 1.),
                    ((y - p.top) as f64 / (p.bottom - p.top - 1) as f64).clamp(0., 1.),
                );
                let color = palette_saturated(s.position.0, s.position.1, s.saturation);
                s.new.color = color;
                sync(h, &mut s);
                return 0;
            }
            let r = rect(h, 20, 432, 420, 25);
            if y >= r.top && y < r.bottom && x >= r.left && x < r.right {
                let i = ((x - r.left) / unit(h, 35)) as usize;
                if let Some(b) = s.swatches.get(i).copied() {
                    s.new = b;
                    (s.position, s.saturation) = color_location(b.color);
                    s.selected = Some(i);
                    sync(h, &mut s);
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let target = BeginPaint(h, &mut ps);
            let mut client = RECT::default();
            GetClientRect(h, &mut client);
            let mut dc = null_mut();
            let buffer = BeginBufferedPaint(target, &client, BPBF_TOPDOWNDIB, null(), &mut dc);
            if buffer == 0 {
                dc = target;
            }
            FillRect(dc, &client, GetSysColorBrush(COLOR_BTNFACE));
            SelectObject(dc, s.font);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, GetSysColor(COLOR_WINDOWTEXT));
            let p = rect(h, 20, 20, 420, 140);
            let size = (p.right - p.left, p.bottom - p.top);
            if s.palette_size != size || s.palette_saturation != s.saturation {
                s.palette_pixels = palette_pixels(size.0, size.1, s.saturation);
                s.palette_saturation = s.saturation;
                s.palette_size = size;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.0,
                    biHeight: -size.1,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            StretchDIBits(
                dc,
                p.left,
                p.top,
                size.0,
                size.1,
                0,
                0,
                size.0,
                size.1,
                s.palette_pixels.as_ptr() as _,
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            let x = p.left + (s.position.0 * (size.0 - 1) as f64).round() as i32;
            let y = p.top + (s.position.1 * (size.1 - 1) as f64).round() as i32;
            let radius = unit(h, 5).max(3);
            let old_brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
            for (color, width, r) in [
                (0, unit(h, 3).max(1), radius + 1),
                (0xffffff, unit(h, 1).max(1), radius),
            ] {
                let pen = CreatePen(PS_SOLID, width, color);
                let old_pen = SelectObject(dc, pen);
                Ellipse(dc, x - r, y - r, x + r + 1, y + r + 1);
                SelectObject(dc, old_pen);
                DeleteObject(pen);
            }
            SelectObject(dc, old_brush);
            for (x, b, label) in [
                (20, s.current, "Current (click to reset)"),
                (235, s.new, "New"),
            ] {
                let mut r = rect(h, x, 170, 205, 20);
                DrawTextW(dc, wide(label).as_ptr(), -1, &mut r, DT_LEFT);
                swatch(dc, rect(h, x, 194, 205, 28), b);
            }
            for (i, b) in s.swatches.iter().enumerate() {
                let r = rect(h, 20 + i as i32 * 35, 432, 30, 25);
                swatch(dc, r, *b);
                if s.selected == Some(i) {
                    let mut outline = r;
                    InflateRect(&mut outline, 2, 2);
                    FrameRect(dc, &outline, GetSysColorBrush(COLOR_HIGHLIGHT));
                }
            }
            if buffer != 0 {
                EndBufferedPaint(buffer, 1);
            }
            EndPaint(h, &ps);
            0
        }
        _ => {
            drop(s);
            DefWindowProcW(h, msg, w, l)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_covers_white_black_and_primary_colors() {
        assert_eq!(palette(0., 0.), 0xffffff);
        assert_eq!(palette(0.5, 1.), 0);
        assert_eq!(palette(0., 0.5), 0xff0000);
        assert_eq!(palette(1. / 3., 0.5), 0x00ff00);
        assert_eq!(palette(2. / 3., 0.5), 0x0000ff);
    }
    #[test]
    fn cached_palette_matches_painted_coordinates_and_dib_color_order() {
        let pixels = palette_pixels(7, 3, 1.);
        assert_eq!(pixels.len(), 21);
        assert_eq!(&pixels[..7], &[0xffffff; 7]);
        assert_eq!(&pixels[14..], &[0; 7]);
        assert_eq!(pixels[7], 0xff0000);
        assert_eq!(pixels[9], 0x00ff00);
        assert_eq!(pixels[11], 0x0000ff);
    }
    #[test]
    fn modal_owner_restores_interaction_on_repeated_close_and_preserves_disabled_owners() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!owner.is_null());
            for _ in 0..3 {
                {
                    let mut modal = ModalOwner::new(owner);
                    assert_eq!(IsWindowEnabled(owner), 0);
                    modal.restore();
                    assert_ne!(IsWindowEnabled(owner), 0);
                }
                assert_ne!(IsWindowEnabled(owner), 0);
            }
            {
                let _modal = ModalOwner::new(owner);
            }
            assert_ne!(IsWindowEnabled(owner), 0);
            EnableWindow(owner, 0);
            {
                let _modal = ModalOwner::new(owner);
            }
            assert_eq!(IsWindowEnabled(owner), 0);
            DestroyWindow(owner);
        }
    }
    #[test]
    fn arbitrary_rgb_colors_map_back_to_the_picker_without_losing_saturation() {
        for r in [0, 17, 64, 128, 230, 255] {
            for g in [0, 17, 64, 128, 230, 255] {
                for b in [0, 17, 64, 128, 230, 255] {
                    let color = (r << 16) | (g << 8) | b;
                    let ((x, y), sat) = color_location(color);
                    let actual = palette_saturated(x, y, sat);
                    for shift in [0, 8, 16] {
                        assert!(
                            (((color >> shift) & 255) as i32 - ((actual >> shift) & 255) as i32)
                                .abs()
                                <= 1
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn title_bar_close_completes_the_modal_result_without_destroying_the_disabled_owner() {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide("StageManagerPrototype.PickerCloseRegression");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                lpszClassName: class.as_ptr(),
                hInstance: instance,
                ..Default::default()
            };
            RegisterClassW(&wc);
            let state = Box::new(RefCell::new(State {
                current: Background {
                    color: 0x123456,
                    opacity: 50,
                },
                new: Background {
                    color: 0x123456,
                    opacity: 50,
                },
                swatches: vec![],
                done: None,
                dragging: false,
                position: (0., 0.),
                saturation: 1.,
                palette_saturation: -1.,
                syncing: false,
                selected: None,
                font: null_mut(),
                palette_pixels: vec![],
                palette_size: (0, 0),
            }));
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                wide("").as_ptr(),
                WS_CAPTION | WS_SYSMENU,
                0,
                0,
                10,
                10,
                owner,
                null_mut(),
                instance,
                &*state as *const RefCell<State> as _,
            );
            assert!(!h.is_null());
            let mut modal = ModalOwner::new(owner);
            SendMessageW(h, WM_SYSCOMMAND, SC_CLOSE as usize, 0);
            assert_eq!(state.borrow().done, Some(false));
            assert_ne!(IsWindow(h), 0);
            modal.restore();
            DestroyWindow(h);
            assert_ne!(IsWindowEnabled(owner), 0);
            DestroyWindow(owner);
        }
    }
}
