//! Windows-following palette and compositor backdrop; no whole-window opacity.
use crate::platform::wide;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{Power::*, Registry::*, SystemServices::GUID_POWER_SAVING_STATUS},
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Controls::*,
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::*,
    },
};
const PROPERTY: windows_sys::core::PCWSTR =
    windows_sys::core::w!("StageManagerPrototype.Appearance");
fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}
unsafe fn preference(name: &str, default: u32) -> u32 {
    let mut value = default;
    let mut size = 4;
    let result = RegGetValueW(
        HKEY_CURRENT_USER,
        wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
        wide(name).as_ptr(),
        RRF_RT_REG_DWORD,
        null_mut(),
        &mut value as *mut u32 as _,
        &mut size,
    );
    if result == ERROR_SUCCESS {
        value
    } else {
        default
    }
}
fn allow_backdrop(high_contrast: bool, transparency: bool, saving: bool, remote: bool) -> bool {
    !high_contrast && transparency && !saving && !remote
}
struct Surface {
    background: HBRUSH,
    pub panel: HBRUSH,
    pub border: HBRUSH,
    pub accent: HBRUSH,
    pub text: COLORREF,
    muted: COLORREF,
    selection: COLORREF,
    pub glass: bool,
    wants_glass: bool,
    dark: bool,
    high_contrast: bool,
    sidebar: bool,
    custom_background: Option<crate::panel_background::Background>,
    blur: Option<crate::backdrop::Layer>,
    blur_attempted: bool,
    blur_error: Option<String>,
    backings_enabled: bool,
}
impl Surface {
    unsafe fn new(wants_glass: bool) -> Self {
        let mut contrast = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            &mut contrast as *mut _ as _,
            0,
        );
        let high = contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
        let dark = !high && preference("AppsUseLightTheme", 1) == 0;
        let mut power = SYSTEM_POWER_STATUS::default();
        GetSystemPowerStatus(&mut power);
        let glass = wants_glass
            && allow_backdrop(
                high,
                preference("EnableTransparency", 1) != 0,
                power.SystemStatusFlag != 0,
                GetSystemMetrics(SM_REMOTESESSION) != 0,
            );
        let (background, panel, border, text, muted) = if high {
            (
                GetSysColor(COLOR_WINDOW),
                GetSysColor(COLOR_WINDOW),
                GetSysColor(COLOR_WINDOWTEXT),
                GetSysColor(COLOR_WINDOWTEXT),
                GetSysColor(COLOR_GRAYTEXT),
            )
        } else if dark {
            (
                rgb(30, 30, 30),
                rgb(40, 40, 40),
                rgb(64, 64, 64),
                rgb(244, 244, 244),
                rgb(185, 185, 185),
            )
        } else {
            (
                rgb(243, 243, 243),
                rgb(252, 252, 252),
                rgb(218, 218, 218),
                rgb(25, 25, 25),
                rgb(90, 90, 90),
            )
        };
        Self {
            high_contrast: high,
            sidebar: false,
            custom_background: None,
            background: CreateSolidBrush(background),
            panel: CreateSolidBrush(panel),
            border: CreateSolidBrush(border),
            accent: CreateSolidBrush(GetSysColor(COLOR_HIGHLIGHT)),
            text,
            muted,
            selection: GetSysColor(COLOR_HIGHLIGHTTEXT),
            glass,
            wants_glass,
            dark,
            blur: None,
            blur_attempted: false,
            blur_error: None,
            backings_enabled: true,
        }
    }
    unsafe fn apply(&mut self, h: HWND) {
        if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 {
            let corners = DWMWCP_DONOTROUND;
            let border = DWMWA_COLOR_NONE;
            DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corners as *const _ as _,
                4,
            );
            DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR as u32, &border as *const _ as _, 4);
        }
        let dark = self.dark as i32;
        DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const _ as _,
            4,
        );
        // Clear alpha compositing without a whole-window material or focus-state fallback.
        let kind = DWMSBT_NONE;
        DwmSetWindowAttribute(
            h,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            &kind as *const _ as _,
            4,
        );
        DwmExtendFrameIntoClientArea(h, &MARGINS::default());
        if self.glass {
            let mut enabled = 0;
            let region = CreateRectRgn(0, 0, -1, -1);
            let settings = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                fEnable: 1,
                hRgnBlur: region,
                fTransitionOnMaximized: 0,
            };
            if DwmIsCompositionEnabled(&mut enabled) < 0
                || enabled == 0
                || region.is_null()
                || DwmEnableBlurBehindWindow(h, &settings) < 0
            {
                self.solid(h);
            } else {
                let allow_host = 1i32;
                let hr = DwmSetWindowAttribute(
                    h,
                    DWMWA_USE_HOSTBACKDROPBRUSH as u32,
                    &allow_host as *const _ as _,
                    4,
                );
                if hr < 0 {
                    self.blur_attempted = true;
                    self.blur_error = Some(format!("host backdrop unavailable ({hr:#x})"));
                }
            }
            if !region.is_null() {
                DeleteObject(region);
            }
        } else {
            self.solid(h);
        }
        EnumChildWindows(h, Some(style_child), 0);
        RedrawWindow(
            h,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_ERASE | RDW_FRAME,
        );
    }
    unsafe fn solid(&mut self, h: HWND) {
        self.glass = false;
        self.blur.take();
        let disable = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE,
            fEnable: 0,
            ..Default::default()
        };
        DwmEnableBlurBehindWindow(h, &disable);
        let kind = DWMSBT_NONE;
        DwmSetWindowAttribute(
            h,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            &kind as *const _ as _,
            4,
        );
        DwmExtendFrameIntoClientArea(h, &MARGINS::default());
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            for b in [self.background, self.panel, self.border, self.accent] {
                DeleteObject(b);
            }
        }
    }
}
unsafe extern "system" fn style_child(h: HWND, _: LPARAM) -> i32 {
    style_button(h);
    1
}
pub unsafe fn style_button(h: HWND) {
    let mut class = [0u16; 32];
    let len = GetClassNameW(h, class.as_mut_ptr(), 32);
    if String::from_utf16_lossy(&class[..len.max(0) as usize]).eq_ignore_ascii_case("button") {
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let kind = style & BS_TYPEMASK as u32;
        if kind != BS_PUSHBUTTON as u32
            && kind != BS_DEFPUSHBUTTON as u32
            && kind != BS_OWNERDRAW as u32
        {
            return;
        }
        SetWindowLongPtrW(
            h,
            GWL_STYLE,
            ((style & !(BS_TYPEMASK as u32)) | BS_OWNERDRAW as u32) as isize,
        );
    }
}
pub struct Style {
    h: HWND,
    power: HPOWERNOTIFY,
    surface: Box<RefCell<Surface>>,
}
impl Style {
    pub fn new(glass: bool) -> Self {
        unsafe {
            BufferedPaintInit();
            Self {
                h: null_mut(),
                power: 0,
                surface: Box::new(RefCell::new(Surface::new(glass))),
            }
        }
    }
    pub unsafe fn sidebar_background(&self) -> crate::panel_background::Background {
        let s = self.surface.borrow();
        let color = brush_color(s.panel);
        s.custom_background
            .unwrap_or(crate::panel_background::Background {
                color: ((color & 255) << 16) | (color & 0xff00) | ((color >> 16) & 255),
                opacity: if s.glass && !s.high_contrast { 12 } else { 100 },
            })
    }
    pub unsafe fn set_sidebar_background(
        &self,
        background: Option<crate::panel_background::Background>,
    ) {
        let mut s = self.surface.borrow_mut();
        s.sidebar = true;
        s.custom_background = background;
        s.backings_enabled = background.is_none();
        s.blur.take();
        s.blur_attempted = background.is_some();
        if !self.h.is_null() {
            RedrawWindow(
                self.h,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_ERASE,
            );
        }
    }
    pub unsafe fn attach(&mut self, h: HWND) {
        self.h = h;
        self.power = RegisterPowerSettingNotification(
            h,
            &GUID_POWER_SAVING_STATUS,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );
        SetPropW(h, PROPERTY, &*self.surface as *const RefCell<Surface> as _);
        self.surface.borrow_mut().apply(h);
    }
    /// A separate blur peer supplies the material behind this clear foreground HWND.
    pub fn clear_foreground(&self) {
        let mut s = self.surface.borrow_mut();
        s.backings_enabled = false;
        s.blur.take();
        s.blur_attempted = true;
    }
    pub unsafe fn begin(&self) -> Paint<'_> {
        Paint::new(self.h, &self.surface)
    }
    pub unsafe fn panel(&self) -> HBRUSH {
        self.surface.borrow().panel
    }
    pub unsafe fn border(&self) -> HBRUSH {
        self.surface.borrow().border
    }
    pub unsafe fn accent(&self) -> HBRUSH {
        self.surface.borrow().accent
    }
    pub fn status(&self) -> String {
        let s = self.surface.borrow();
        if !s.glass {
            "Appearance: solid fallback".into()
        } else if !s.backings_enabled {
            "Appearance: clear foreground over blur peer".into()
        } else if s.blur.is_some() {
            "Appearance: clear background + local compositor blur".into()
        } else if let Some(error) = &s.blur_error {
            format!("Appearance: clear + tinted backings; {error}")
        } else {
            "Appearance: clear; local blur pending first paint".into()
        }
    }
    pub fn muted(&self) -> COLORREF {
        self.surface.borrow().muted
    }
    pub fn text(&self) -> COLORREF {
        self.surface.borrow().text
    }
}
impl Drop for Style {
    fn drop(&mut self) {
        unsafe {
            if !self.h.is_null()
                && IsWindow(self.h) != 0
                && GetPropW(self.h, PROPERTY) == &*self.surface as *const RefCell<Surface> as _
            {
                RemovePropW(self.h, PROPERTY);
            }
            if self.power != 0 {
                UnregisterPowerSettingNotification(self.power);
            }
            BufferedPaintUnInit();
        }
    }
}
/// Buffered alpha is zero only in the shell; explicit content panels remain opaque.
pub struct Paint<'a> {
    surface: &'a RefCell<Surface>,
    backings: RefCell<Vec<RECT>>,
    pub dc: HDC,
    h: HWND,
    ps: PAINTSTRUCT,
    buffer: isize,
    glass: bool,
}
impl<'a> Paint<'a> {
    unsafe fn new(h: HWND, cell: &'a RefCell<Surface>) -> Self {
        let mut ps = std::mem::zeroed();
        let target = BeginPaint(h, &mut ps);
        let mut client = RECT::default();
        GetClientRect(h, &mut client);
        let mut dc = null_mut();
        let buffer = BeginBufferedPaint(target, &client, BPBF_TOPDOWNDIB, null(), &mut dc);
        let mut s = cell.borrow_mut();
        if buffer == 0 {
            dc = target;
            s.solid(h);
        }
        if s.glass && s.backings_enabled && !s.blur_attempted && IsWindowVisible(h) != 0 {
            s.blur_attempted = true;
            match crate::backdrop::Layer::new(h) {
                Ok(layer) => s.blur = Some(layer),
                Err(error) => s.blur_error = Some(error.to_string()),
            }
        }
        FillRect(
            dc,
            &client,
            if s.glass {
                GetStockObject(BLACK_BRUSH) as HBRUSH
            } else {
                s.background
            },
        );
        SetBkColor(dc, brush_color(s.panel));
        if buffer != 0 {
            BufferedPaintSetAlpha(buffer, null(), if s.glass { 0 } else { 255 });
        }
        if s.sidebar {
            fill_sidebar(dc, buffer, client, &s);
        }
        Self {
            surface: cell,
            backings: RefCell::new(Vec::new()),
            dc,
            h,
            ps,
            buffer,
            glass: s.glass,
        }
    }
    pub unsafe fn sidebar_frame(&self, rect: RECT) {
        let s = self.surface.borrow();
        if !self.glass || s.high_contrast {
            FrameRect(self.dc, &rect, s.border);
            return;
        }
        for edge in [
            RECT {
                bottom: rect.top + 1,
                ..rect
            },
            RECT {
                top: rect.bottom - 1,
                ..rect
            },
            RECT {
                right: rect.left + 1,
                ..rect
            },
            RECT {
                left: rect.right - 1,
                ..rect
            },
        ] {
            draw_alpha_fill(
                self.dc,
                self.buffer,
                edge,
                s.custom_background
                    .unwrap_or(crate::panel_background::Background {
                        color: 0x808080,
                        opacity: 28,
                    }),
            );
        }
    }
    pub unsafe fn edge_hint(&self, rect: RECT) {
        let s = self.surface.borrow();
        let a = crate::panel_geometry::Side::from_window(self.h)
            .strip([rect.left, rect.top, rect.right, rect.bottom], 1);
        let rect = RECT {
            left: a[0],
            top: a[1],
            right: a[2],
            bottom: a[3],
        };
        draw_edge_hint(
            self.dc,
            self.buffer,
            rect,
            !self.glass || s.high_contrast,
            if s.high_contrast {
                s.text
            } else {
                rgb(128, 128, 128)
            },
        );
    }
    pub unsafe fn placeholder(&self, rect: RECT, label: &str) {
        let s = self.surface.borrow();
        let panel = s.panel;
        let border = s.border;
        let muted = s.muted;
        drop(s);
        self.opaque(rect, panel);
        self.frame(rect, border);
        self.text(
            label,
            rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            muted,
        );
    }
    pub unsafe fn opaque(&self, rect: RECT, brush: HBRUSH) {
        FillRect(self.dc, &rect, brush);
    }
    /// Empty surfaces stay clear; solid fallback retains its normal panel fill.
    pub unsafe fn surface(&self, rect: RECT, brush: HBRUSH) {
        if !self.glass || self.buffer == 0 {
            self.opaque(rect, brush);
        }
    }
    /// Only explicit text/action backings enter the compositor visual tree.
    pub unsafe fn backing(&self, rect: RECT, brush: HBRUSH) {
        if !self.glass || self.buffer == 0 {
            self.opaque(rect, brush);
            return;
        }
        if !self.surface.borrow().backings_enabled {
            return;
        }
        let Some(visible) = clipped(self.dc, rect) else {
            return;
        };
        self.backings.borrow_mut().push(visible);
        let alpha = if self.surface.borrow().blur.is_some() {
            40u8
        } else {
            190u8
        };
        let color = brush_color(brush);
        let premul = |v: u32| ((v * alpha as u32 + 127) / 255) as u8;
        let tint = CreateSolidBrush(rgb(
            premul(color & 255),
            premul((color >> 8) & 255),
            premul((color >> 16) & 255),
        ));
        FillRect(self.dc, &rect, tint);
        DeleteObject(tint);
        if let Some(rect) = clipped(self.dc, rect) {
            BufferedPaintSetAlpha(self.buffer, &rect, alpha);
        }
    }
    /// A flyout backing has stable geometry even when only a dirty subregion repaints.
    pub unsafe fn whole_backing(&self, rect: RECT, brush: HBRUSH) {
        self.backing(rect, brush);
        if self.glass && self.buffer != 0 && self.surface.borrow().backings_enabled {
            self.backings.borrow_mut().push(rect);
        }
    }
    pub unsafe fn active_marker(&self, area: RECT, dpi: u32, brush: HBRUSH) {
        let marker = active_marker_rect(area, dpi);
        draw_active_marker(self.dc, marker, brush);
        if self.buffer != 0 {
            BufferedPaintSetAlpha(self.buffer, &marker, 255);
        }
    }
    pub unsafe fn frame(&self, rect: RECT, brush: HBRUSH) {
        FrameRect(self.dc, &rect, brush);
        if self.glass && self.buffer != 0 {
            opaque_frame(self.buffer, self.dc, rect);
        }
        if !self.surface.borrow().high_contrast
            && rect.right - rect.left > 6
            && rect.bottom - rect.top > 6
        {
            let mut ring = rect;
            for color in [0x00ffffff, 0] {
                InflateRect(&mut ring, -1, -1);
                let b = CreateSolidBrush(color);
                FrameRect(self.dc, &ring, b);
                DeleteObject(b);
                if self.glass && self.buffer != 0 {
                    opaque_frame(self.buffer, self.dc, ring);
                }
            }
        }
    }
    pub unsafe fn text(&self, text: &str, mut rect: RECT, flags: u32, color: COLORREF) {
        let value = wide(text);
        if self.glass
            && self.buffer != 0
            && composited_text(
                self.h,
                self.dc,
                value.as_ptr(),
                (value.len() - 1) as i32,
                &rect,
                flags,
                color,
            )
        {
            return;
        }
        if self.glass && self.buffer != 0 {
            // Theme text unavailable: use a local solid label, never invisible GDI text.
            let bg = CreateSolidBrush(GetBkColor(self.dc));
            FillRect(self.dc, &rect, bg);
            DeleteObject(bg);
        }
        SetTextColor(self.dc, color);
        outlined_text(
            self.h,
            self.dc,
            value.as_ptr(),
            (value.len() - 1) as i32,
            &mut rect,
            flags,
        );
        if self.glass && self.buffer != 0 {
            if let Some(rect) = clipped(self.dc, rect) {
                BufferedPaintSetAlpha(self.buffer, &rect, 255);
            }
        }
    }
    /// Capture visible bounds before callers restore the drawing clip. Alpha writes do not honor the DC clip.
    pub unsafe fn record_opaque(&self, rect: RECT, regions: &mut Vec<RECT>) {
        record_opaque_region(self.dc, rect, regions);
    }
    // Call after drawing: GDI text and bitmaps can clear alpha while painting.
    pub unsafe fn finish(self, opaque: &[RECT]) {
        {
            let mut s = self.surface.borrow_mut();
            if let Some(blur) = s.blur.as_mut() {
                if let Err(error) = blur.update(&self.backings.borrow()) {
                    s.blur.take();
                    s.blur_error = Some(error.to_string());
                }
            }
        }
        if self.buffer != 0 {
            if self.glass {
                apply_opaque_regions(self.buffer, opaque);
            } else {
                BufferedPaintSetAlpha(self.buffer, null(), 255);
            }
            EndBufferedPaint(self.buffer, 1);
        }
        EndPaint(self.h, &self.ps);
    }
}
pub unsafe fn handle(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let ptr = GetPropW(h, PROPERTY) as *const RefCell<Surface>;
    if ptr.is_null() {
        return None;
    }
    if msg == WM_NCDESTROY {
        RemovePropW(h, PROPERTY);
        return None;
    }
    if matches!(
        msg,
        WM_SETTINGCHANGE
            | WM_THEMECHANGED
            | WM_DWMCOMPOSITIONCHANGED
            | WM_POWERBROADCAST
            | WM_SYSCOLORCHANGE
    ) {
        if let Ok(mut s) = (*ptr).try_borrow_mut() {
            let wants = s.wants_glass;
            let mut next = Surface::new(wants);
            next.backings_enabled = s.backings_enabled;
            next.sidebar = s.sidebar;
            next.custom_background = s.custom_background;
            if next.glass {
                next.blur = s.blur.take();
                next.blur_attempted = s.blur_attempted;
                next.blur_error = s.blur_error.take();
            }
            *s = next;
            s.apply(h);
        }
        return None;
    }
    let Ok(s) = (*ptr).try_borrow() else {
        return None;
    };
    match msg {
        WM_ERASEBKGND => Some(1),
        WM_CTLCOLORLISTBOX if s.glass => {
            SetTextColor(w as HDC, s.text);
            SetBkColor(w as HDC, 0);
            Some(GetStockObject(BLACK_BRUSH) as isize)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT | WM_CTLCOLORBTN => {
            let dc = w as HDC;
            SetBkMode(dc, OPAQUE as i32);
            SetTextColor(dc, s.text);
            SetBkColor(dc, brush_color(s.panel));
            Some(s.panel as isize)
        }
        WM_DRAWITEM => {
            let d = &*(l as *const DRAWITEMSTRUCT);
            if d.CtlType == ODT_STATIC {
                paint_static(&s, d);
                return Some(1);
            }
            if d.CtlType == ODT_LISTBOX {
                paint_list_item(&s, d);
                return Some(1);
            }
            if d.CtlType != ODT_BUTTON {
                return None;
            }
            let mut dc = null_mut();
            let buffer = BeginBufferedPaint(d.hDC, &d.rcItem, BPBF_TOPDOWNDIB, null(), &mut dc);
            if buffer == 0 {
                dc = d.hDC;
            }
            let ghost = s.glass
                && buffer != 0
                && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
                && d.itemState & ODS_SELECTED == 0;
            FillRect(
                dc,
                &d.rcItem,
                if ghost {
                    GetStockObject(BLACK_BRUSH) as HBRUSH
                } else {
                    s.panel
                },
            );
            if ghost {
                BufferedPaintSetAlpha(buffer, null(), 0);
                if s.sidebar {
                    fill_sidebar(dc, buffer, d.rcItem, &s);
                }
            }
            let primary = d.CtlID == 303;
            let rail = GetPropW(d.hwndItem, windows_sys::core::w!("StageManager.Rail")) as usize;
            if rail == 0
                && ((!ghost && d.CtlID != crate::controls::APP_TOGGLE as u32)
                    || d.itemState & ODS_FOCUS != 0)
            {
                FrameRect(
                    dc,
                    &d.rcItem,
                    if primary || d.itemState & ODS_FOCUS != 0 {
                        s.accent
                    } else {
                        s.border
                    },
                );
            }
            if d.itemState & ODS_SELECTED != 0 {
                FillRect(dc, &d.rcItem, s.accent);
            }
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(
                dc,
                if d.itemState & ODS_DISABLED != 0 {
                    s.muted
                } else if !s.high_contrast
                    && (d.CtlID == crate::controls::SHOW_DESKTOP as u32
                        || d.CtlID == crate::controls::DIAGNOSTICS as u32
                        || d.CtlID == crate::controls::NEW_GROUP as u32)
                {
                    0x00ffffff
                } else if d.itemState & ODS_SELECTED != 0 {
                    s.selection
                } else {
                    s.text
                },
            );
            let font = SendMessageW(d.hwndItem, WM_GETFONT, 0, 0) as HFONT;
            let old = if !font.is_null() {
                SelectObject(dc, font)
            } else {
                null_mut()
            };
            if d.CtlID == crate::controls::VIEW_DESKTOP as u32 {
                crate::desktop_icon::draw(
                    dc,
                    d.rcItem,
                    if d.itemState & ODS_DISABLED != 0 {
                        s.muted
                    } else if s.high_contrast {
                        s.text
                    } else {
                        0xffffff
                    },
                    !GetPropW(
                        d.hwndItem,
                        windows_sys::core::w!("StageManager.DesktopReturn"),
                    )
                    .is_null(),
                );
                if !old.is_null() {
                    SelectObject(dc, old);
                }
                if buffer != 0 {
                    if ghost {
                        opaque_drawn_pixels(buffer, d.rcItem);
                    } else {
                        BufferedPaintSetAlpha(buffer, null(), 255);
                    }
                    if d.itemState & ODS_DISABLED != 0 {
                        fade_buffer(buffer, d.rcItem, 144);
                    }
                    EndBufferedPaint(buffer, 1);
                }
                return Some(1);
            }
            if d.CtlID == crate::controls::NEW_GROUP as u32
                && !GetPropW(d.hwndItem, windows_sys::core::w!("StageManager.IconOnly")).is_null()
            {
                crate::group_icon::draw(
                    dc,
                    d.rcItem,
                    if s.high_contrast { s.text } else { 0xffffff },
                    true,
                );
                if !old.is_null() {
                    SelectObject(dc, old);
                }
                if buffer != 0 {
                    if ghost {
                        opaque_drawn_pixels(buffer, d.rcItem);
                    } else {
                        BufferedPaintSetAlpha(buffer, null(), 255);
                    }
                    EndBufferedPaint(buffer, 1);
                }
                return Some(1);
            }
            if d.CtlID == crate::controls::SIDEBAR_AUTO_HIDE as u32
                || d.CtlID == crate::controls::DIAGNOSTICS as u32
            {
                let toggle = d.CtlID == crate::controls::SIDEBAR_AUTO_HIDE as u32;
                let enabled = !GetPropW(
                    d.hwndItem,
                    windows_sys::core::w!("StageManager.AutoHideEnabled"),
                )
                .is_null();
                if toggle && enabled {
                    FrameRect(dc, &d.rcItem, s.accent);
                }
                if toggle {
                    draw_sidebar_toggle(
                        dc,
                        d.rcItem,
                        GetDpiForWindow(h).max(96),
                        if s.high_contrast { s.text } else { 0x00ffffff },
                        enabled,
                        crate::panel_geometry::Side::from_window(h),
                        !s.high_contrast,
                    );
                } else {
                    draw_menu_icon(
                        dc,
                        d.rcItem,
                        GetDpiForWindow(h).max(96),
                        if s.high_contrast { s.text } else { 0x00ffffff },
                        !s.high_contrast,
                    );
                }
                if !old.is_null() {
                    SelectObject(dc, old);
                }
                if buffer != 0 {
                    if ghost {
                        opaque_drawn_pixels(buffer, d.rcItem);
                    } else {
                        BufferedPaintSetAlpha(buffer, null(), 255);
                    }
                    EndBufferedPaint(buffer, 1);
                }
                return Some(1);
            }
            if rail != 0 {
                // The same APP_TOGGLE control retains its caption and action in either layout.
                let dpi = GetDpiForWindow(h).max(96) as f64 / 96.;
                let size = (28. * dpi).round() as i32;
                let x = (d.rcItem.right - size) / 2;
                let y = d.rcItem.top + (4. * dpi).round() as i32;
                let icon =
                    GetPropW(d.hwndItem, windows_sys::core::w!("StageManager.RailIcon")) as HICON;
                let badge = RECT {
                    left: x - 1,
                    top: y - 1,
                    right: x + size + 1,
                    bottom: y + size + 1,
                };
                FillRect(dc, &badge, s.panel);
                if !GetPropW(d.hwndItem, windows_sys::core::w!("StageManager.GroupIcon")).is_null()
                {
                    crate::group_icon::draw(
                        dc,
                        RECT {
                            left: x,
                            top: y,
                            right: x + size,
                            bottom: y + size,
                        },
                        s.text,
                        false,
                    );
                } else {
                    DrawIconEx(dc, x, y, icon, size, size, 0, null_mut(), DI_NORMAL);
                }
                let count = wide(&(rail - 1).to_string());
                let mut r = d.rcItem;
                r.top = y + size;
                let flags = DT_CENTER | DT_SINGLELINE | DT_VCENTER;
                if !composited_text(
                    h,
                    dc,
                    count.as_ptr(),
                    (count.len() - 1) as i32,
                    &r,
                    flags,
                    s.text,
                ) {
                    FillRect(dc, &r, s.panel);
                    outlined_text(h, dc, count.as_ptr(), -1, &mut r, flags);
                    if buffer != 0 {
                        BufferedPaintSetAlpha(buffer, &r, 255);
                    }
                }
                // Keep keyboard focus visible without an outer square around icon tiles.
                if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 {
                    let px = |v: f64| {
                        (v * GetDpiForWindow(d.hwndItem).max(96) as f64 / 96.).round() as i32
                    };
                    let focus = RECT {
                        left: d.rcItem.left + px(12.),
                        right: d.rcItem.right - px(12.),
                        top: d.rcItem.bottom - px(4.),
                        bottom: d.rcItem.bottom - px(1.),
                    };
                    FillRect(dc, &focus, s.accent);
                    FrameRect(dc, &focus, GetStockObject(BLACK_BRUSH) as HBRUSH);
                    if buffer != 0 {
                        BufferedPaintSetAlpha(buffer, &focus, 255);
                    }
                }
                // Focus can outline a different button; the solid marker identifies the actual active group/app.
                if !GetPropW(d.hwndItem, windows_sys::core::w!("StageManager.RailActive")).is_null()
                {
                    let marker = active_marker_rect(d.rcItem, GetDpiForWindow(d.hwndItem).max(96));
                    draw_active_marker(dc, marker, s.accent);
                    if buffer != 0 {
                        BufferedPaintSetAlpha(buffer, &marker, 255);
                    }
                }
                if !old.is_null() {
                    SelectObject(dc, old);
                }
                if buffer != 0 {
                    if !ghost {
                        BufferedPaintSetAlpha(buffer, null(), 255);
                    }
                    BufferedPaintSetAlpha(buffer, &badge, 255);
                    EndBufferedPaint(buffer, 1);
                }
                return Some(1);
            }
            let mut label = vec![0; GetWindowTextLengthW(d.hwndItem).max(0) as usize + 1];
            let len = GetWindowTextW(d.hwndItem, label.as_mut_ptr(), label.len() as i32);
            let mut rect = d.rcItem;
            let inset = (8. * GetDpiForWindow(h).max(96) as f64 / 96.).round() as i32;
            rect.left += inset;
            rect.right -= inset;
            let flags = DT_SINGLELINE
                | DT_VCENTER
                | DT_END_ELLIPSIS
                | if d.CtlID == crate::controls::APP_TOGGLE as u32 {
                    DT_LEFT
                } else {
                    DT_CENTER
                };
            let composited = ghost
                && composited_text(h, dc, label.as_ptr(), len, &rect, flags, GetTextColor(dc));
            if !composited {
                if ghost {
                    FillRect(dc, &d.rcItem, s.panel);
                }
                outlined_text(
                    h,
                    dc,
                    label.as_ptr(),
                    len,
                    &mut rect,
                    DT_SINGLELINE
                        | DT_VCENTER
                        | DT_END_ELLIPSIS
                        | if d.CtlID == crate::controls::APP_TOGGLE as u32 {
                            DT_LEFT
                        } else {
                            DT_CENTER
                        },
                );
            }
            if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 {
                InflateRect(&mut rect, -2, -2);
                DrawFocusRect(dc, &rect);
            }
            if !old.is_null() {
                SelectObject(dc, old);
            }
            if buffer != 0 {
                if !composited {
                    BufferedPaintSetAlpha(buffer, null(), 255);
                } else if d.itemState & ODS_FOCUS != 0 {
                    opaque_frame(buffer, dc, d.rcItem);
                }
                if ghost
                    && d.CtlID == crate::controls::SHOW_DESKTOP as u32
                    && d.itemState & ODS_DISABLED != 0
                {
                    fade_buffer(buffer, d.rcItem, 160);
                }
                EndBufferedPaint(buffer, 1);
            }
            Some(1)
        }
        _ => None,
    }
}
unsafe fn draw_alpha_fill(
    dc: HDC,
    buffer: isize,
    r: RECT,
    background: crate::panel_background::Background,
) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let [red, green, blue, alpha] = background.premultiplied();
    // GDI honors child-window holes in the DC clip; SetAlpha does not.
    // Write color and alpha together so clipped toolbar edges never expose
    // black, unpainted pixels in the composited background.
    if buffer != 0 {
        let mut bits = null_mut();
        let mut stride = 0;
        let mut bounds = RECT::default();
        if GetBufferedPaintTargetRect(buffer, &mut bounds) >= 0
            && GetBufferedPaintBits(buffer, &mut bits, &mut stride) >= 0
            && !bits.is_null()
            && stride > 0
        {
            for y in r.top.max(bounds.top)..r.bottom.min(bounds.bottom) {
                for x in
                    r.left.max(bounds.left)..r.right.min(bounds.right).min(bounds.left + stride)
                {
                    *bits.offset(((y - bounds.top) * stride + x - bounds.left) as isize) =
                        RGBQUAD {
                            rgbBlue: blue,
                            rgbGreen: green,
                            rgbRed: red,
                            rgbReserved: alpha,
                        };
                }
            }
            return;
        }
    }
    let brush = CreateSolidBrush(rgb(red, green, blue));
    FillRect(dc, &r, brush);
    DeleteObject(brush);
    if buffer != 0 {
        BufferedPaintSetAlpha(buffer, &r, alpha);
    }
}
unsafe fn fill_sidebar(dc: HDC, buffer: isize, r: RECT, s: &Surface) {
    if s.high_contrast {
        return;
    }
    let color = brush_color(s.panel);
    let default_color = ((color & 255) << 16) | (color & 0xff00) | ((color >> 16) & 255);
    let mut background = s
        .custom_background
        .unwrap_or(crate::panel_background::Background {
            color: default_color,
            opacity: 12,
        });
    if !s.glass || buffer == 0 {
        background.opacity = 100;
    }
    draw_alpha_fill(dc, buffer, r, background);
}
/// Consistent, larger three-line menu icon in both sidebar layouts.
unsafe fn draw_menu_icon(dc: HDC, r: RECT, dpi: u32, color: COLORREF, halo: bool) {
    let px = |v: f64| (v * dpi as f64 / 96.).round() as i32;
    let left = (r.left + r.right - px(20.)) / 2;
    let top = (r.top + r.bottom - px(14.)) / 2;
    for (color, width) in [(rgb(1, 1, 1), px(5.).max(1)), (color, px(2.).max(1))] {
        if !halo && width > px(2.).max(1) {
            continue;
        }
        let pen = CreatePen(PS_SOLID, width, color);
        let old = SelectObject(dc, pen);
        for y in [0., 7., 14.] {
            MoveToEx(dc, left, top + px(y), null_mut());
            LineTo(dc, left + px(20.), top + px(y));
        }
        SelectObject(dc, old);
        DeleteObject(pen);
    }
}
/// One physical pixel is visible; the rest of the reserved hover target stays clear.
unsafe fn draw_edge_hint(dc: HDC, buffer: isize, r: RECT, solid: bool, color: COLORREF) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let line = RECT {
        right: r.left + 1,
        ..r
    };
    let color = if solid {
        color
    } else {
        rgb(
            ((color & 255) * 96 / 255) as u8,
            (((color >> 8) & 255) * 96 / 255) as u8,
            (((color >> 16) & 255) * 96 / 255) as u8,
        )
    };
    let brush = CreateSolidBrush(color);
    FillRect(dc, &line, brush);
    DeleteObject(brush);
    if buffer != 0 {
        BufferedPaintSetAlpha(buffer, &line, if solid { 255 } else { 96 });
    }
}
/// A native panel outline/divider and direction arrow, with the same halo as text.
unsafe fn draw_sidebar_toggle(
    dc: HDC,
    r: RECT,
    dpi: u32,
    color: COLORREF,
    enabled: bool,
    side: crate::panel_geometry::Side,
    halo: bool,
) {
    let unit = dpi as f64 / 96.;
    let px = |v: f64| (v * unit).round() as i32;
    let left = (r.left + r.right - px(18.)) / 2;
    let top = (r.top + r.bottom - px(16.)) / 2;
    let x = |v: f64| left + side.local_x(px(v), px(18.));
    let brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    for (color, width) in [(rgb(1, 1, 1), px(4.).max(1)), (color, px(1.).max(1))] {
        if !halo && width > px(1.).max(1) {
            continue;
        }
        let pen = CreatePen(PS_SOLID, width, color);
        let old = SelectObject(dc, pen);
        Rectangle(dc, left, top, left + px(18.), top + px(16.));
        MoveToEx(dc, x(6.), top, null_mut());
        LineTo(dc, x(6.), top + px(16.));
        let tip = if enabled { 16. } else { 9. };
        let tail = if enabled { 9. } else { 16. };
        let wing = if enabled { 13. } else { 12. };
        MoveToEx(dc, x(tail), top + px(8.), null_mut());
        LineTo(dc, x(tip), top + px(8.));
        MoveToEx(dc, x(wing), top + px(5.), null_mut());
        LineTo(dc, x(tip), top + px(8.));
        LineTo(dc, x(wing), top + px(11.));
        SelectObject(dc, old);
        DeleteObject(pen);
    }
    SelectObject(dc, brush);
}
/// GDI strokes clear alpha; preserve just their pixels on the clear surface.
unsafe fn opaque_drawn_pixels(buffer: isize, r: RECT) {
    let mut bits = null_mut();
    let mut stride = 0;
    if GetBufferedPaintBits(buffer, &mut bits, &mut stride) >= 0 && !bits.is_null() && stride > 0 {
        for y in 0..(r.bottom - r.top).max(0) {
            let row = std::slice::from_raw_parts_mut(
                bits.offset(y as isize * stride as isize),
                (r.right - r.left).max(0).min(stride) as usize,
            );
            for pixel in row {
                if pixel.rgbReserved == 0
                    && (pixel.rgbRed != 0 || pixel.rgbGreen != 0 || pixel.rgbBlue != 0)
                {
                    pixel.rgbReserved = 255;
                }
            }
        }
    } else {
        BufferedPaintSetAlpha(buffer, null(), 255);
    }
}
/// Dim text and its halo together, keeping premultiplied color valid.
unsafe fn fade_buffer(buffer: isize, r: RECT, alpha: u16) {
    let mut bits = null_mut();
    let mut stride = 0;
    if GetBufferedPaintBits(buffer, &mut bits, &mut stride) >= 0 && !bits.is_null() && stride > 0 {
        for y in 0..(r.bottom - r.top).max(0) {
            let row = std::slice::from_raw_parts_mut(
                bits.offset(y as isize * stride as isize),
                (r.right - r.left).max(0).min(stride) as usize,
            );
            for p in row {
                p.rgbRed = (p.rgbRed as u16 * alpha / 255) as u8;
                p.rgbGreen = (p.rgbGreen as u16 * alpha / 255) as u8;
                p.rgbBlue = (p.rgbBlue as u16 * alpha / 255) as u8;
                p.rgbReserved = (p.rgbReserved as u16 * alpha / 255) as u8;
            }
        }
    }
}
unsafe fn record_opaque_region(dc: HDC, rect: RECT, regions: &mut Vec<RECT>) {
    if let Some(visible) = clipped(dc, rect) {
        regions.push(visible);
    }
}
unsafe fn apply_opaque_regions(buffer: isize, regions: &[RECT]) {
    for r in regions {
        BufferedPaintSetAlpha(buffer, r, 255);
    }
}
unsafe fn clipped(dc: HDC, rect: RECT) -> Option<RECT> {
    let mut clip = RECT::default();
    GetClipBox(dc, &mut clip);
    let result = RECT {
        left: rect.left.max(clip.left),
        top: rect.top.max(clip.top),
        right: rect.right.min(clip.right),
        bottom: rect.bottom.min(clip.bottom),
    };
    (result.right > result.left && result.bottom > result.top).then_some(result)
}
unsafe fn opaque_frame(buffer: isize, dc: HDC, r: RECT) {
    for edge in [
        RECT {
            bottom: r.top + 1,
            ..r
        },
        RECT {
            top: r.bottom - 1,
            ..r
        },
        RECT {
            right: r.left + 1,
            ..r
        },
        RECT {
            left: r.right - 1,
            ..r
        },
    ] {
        if let Some(rect) = clipped(dc, edge) {
            BufferedPaintSetAlpha(buffer, &rect, 255);
        }
    }
}
fn contrasting_color(color: COLORREF) -> COLORREF {
    let brightness = (color & 255) * 299 + ((color >> 8) & 255) * 587 + ((color >> 16) & 255) * 114;
    if brightness >= 128000 {
        0
    } else {
        0x00ffffff
    }
}
unsafe fn text_outline_enabled(mut h: HWND) -> bool {
    while !h.is_null() {
        let p = GetPropW(h, PROPERTY) as *const RefCell<Surface>;
        if !p.is_null() {
            return (*p).try_borrow().map(|s| !s.high_contrast).unwrap_or(false);
        }
        if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CHILD == 0 {
            break;
        }
        h = GetParent(h);
    }
    false
}
/// Explicit glyph halo for the solid GDI fallback, including selected list rows.
unsafe fn outlined_text(
    h: HWND,
    dc: HDC,
    text: windows_sys::core::PCWSTR,
    len: i32,
    rect: &mut RECT,
    flags: u32,
) {
    let color = GetTextColor(dc);
    if text_outline_enabled(h) {
        SetTextColor(dc, contrasting_color(color));
        let radius = (GetDpiForWindow(h).max(96) as f64 / 96.).round() as i32;
        for (x, y) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let mut shifted = *rect;
            OffsetRect(&mut shifted, x * radius, y * radius);
            DrawTextW(dc, text, len, &mut shifted, flags);
        }
        SetTextColor(dc, color);
    }
    DrawTextW(dc, text, len, rect, flags);
}
unsafe fn composited_text(
    h: HWND,
    dc: HDC,
    text: windows_sys::core::PCWSTR,
    len: i32,
    rect: &RECT,
    flags: u32,
    color: COLORREF,
) -> bool {
    let theme = OpenThemeData(h, windows_sys::core::w!("WINDOW"));
    if theme == 0 {
        return false;
    }
    let mut opts = DTTOPTS {
        dwSize: std::mem::size_of::<DTTOPTS>() as u32,
        dwFlags: DTT_COMPOSITED | DTT_TEXTCOLOR,
        crText: color,
        ..Default::default()
    };
    // Explicit passes also work for owner-drawn child HWNDs and Windows themes
    // that ignore DTT_BORDERSIZE on WINDOW text parts.
    if text_outline_enabled(h) {
        opts.crText = contrasting_color(color);
        let radius = (GetDpiForWindow(h).max(96) as f64 / 96.).round() as i32;
        for (x, y) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let mut shifted = *rect;
            OffsetRect(&mut shifted, x * radius, y * radius);
            if DrawThemeTextEx(theme, dc, 0, 0, text, len, flags, &mut shifted, &opts) < 0 {
                CloseThemeData(theme);
                return false;
            }
        }
        opts.crText = color;
    }
    let mut bounds = *rect;
    let result = DrawThemeTextEx(theme, dc, 0, 0, text, len, flags, &mut bounds, &opts);
    CloseThemeData(theme);
    result >= 0
}
// Get the solid brush color for native controls without keeping a selected brush.
unsafe fn brush_color(brush: HBRUSH) -> COLORREF {
    let mut value = LOGBRUSH::default();
    GetObjectW(
        brush,
        std::mem::size_of::<LOGBRUSH>() as i32,
        &mut value as *mut _ as _,
    );
    value.lbColor
}
/// Solid, alpha-correct rows for the native list on a compositor-backed flyout.
unsafe fn paint_list_item(s: &Surface, item: &DRAWITEMSTRUCT) {
    let mut dc = null_mut();
    let buffer = BeginBufferedPaint(item.hDC, &item.rcItem, BPBF_TOPDOWNDIB, null(), &mut dc);
    if buffer == 0 {
        dc = item.hDC;
    }
    let unavailable = item.itemData == 0
        && !GetPropW(
            item.hwndItem,
            windows_sys::core::w!("StageManager.MembershipActions"),
        )
        .is_null();
    let selected = item.itemState & ODS_SELECTED != 0 && !unavailable;
    let mut glass = s.glass && buffer != 0 && !selected;
    FillRect(
        dc,
        &item.rcItem,
        if glass {
            GetStockObject(BLACK_BRUSH) as HBRUSH
        } else if selected {
            s.accent
        } else {
            s.panel
        },
    );
    if glass {
        BufferedPaintSetAlpha(buffer, null(), 0);
    }
    SetBkMode(dc, TRANSPARENT as i32);
    let text_color = if unavailable {
        s.muted
    } else if selected {
        s.selection
    } else {
        s.text
    };
    SetTextColor(dc, text_color);
    let font = SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as HFONT;
    let previous = if font.is_null() {
        null_mut()
    } else {
        SelectObject(dc, font)
    };
    if item.itemID != u32::MAX {
        let count = SendMessageW(item.hwndItem, LB_GETTEXTLEN, item.itemID as usize, 0);
        if (0..32768).contains(&count) {
            let mut title = vec![0u16; count as usize + 1];
            let len = SendMessageW(
                item.hwndItem,
                LB_GETTEXT,
                item.itemID as usize,
                title.as_mut_ptr() as isize,
            );
            if len >= 0 {
                let inset =
                    (8. * GetDpiForWindow(item.hwndItem).max(96) as f64 / 96.).round() as i32;
                let mut rect = item.rcItem;
                rect.left += inset;
                rect.right -= inset;
                if !GetPropW(
                    item.hwndItem,
                    windows_sys::core::w!("StageManager.MembershipActions"),
                )
                .is_null()
                {
                    rect.right -= ((if unavailable { 148. } else { 72. })
                        * GetDpiForWindow(item.hwndItem).max(96) as f64
                        / 96.)
                        .round() as i32;
                }
                let flags = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX;
                if !glass
                    || !composited_text(
                        item.hwndItem,
                        dc,
                        title.as_ptr(),
                        len as i32,
                        &rect,
                        flags,
                        text_color,
                    )
                {
                    if glass {
                        FillRect(dc, &item.rcItem, s.panel);
                        glass = false;
                    }
                    outlined_text(
                        item.hwndItem,
                        dc,
                        title.as_ptr(),
                        len as i32,
                        &mut rect,
                        flags,
                    );
                }
            }
        }
    }
    if item.itemState & ODS_FOCUS != 0 && item.itemState & ODS_NOFOCUSRECT == 0 {
        let mut rect = item.rcItem;
        InflateRect(&mut rect, -2, -2);
        DrawFocusRect(dc, &rect);
        if glass {
            opaque_frame(buffer, dc, rect);
        }
    }
    if !previous.is_null() {
        SelectObject(dc, previous);
    }
    if buffer != 0 {
        if !glass {
            BufferedPaintSetAlpha(buffer, null(), 255);
        }
        EndBufferedPaint(buffer, 1);
    }
}

unsafe fn paint_static(s: &Surface, item: &DRAWITEMSTRUCT) {
    let mut dc = null_mut();
    let buffer = BeginBufferedPaint(item.hDC, &item.rcItem, BPBF_TOPDOWNDIB, null(), &mut dc);
    if buffer == 0 {
        dc = item.hDC;
    }
    let glass = s.glass && buffer != 0;
    FillRect(
        dc,
        &item.rcItem,
        if glass {
            GetStockObject(BLACK_BRUSH) as HBRUSH
        } else {
            s.panel
        },
    );
    if glass {
        BufferedPaintSetAlpha(buffer, null(), 0);
    }
    let font = SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as HFONT;
    let old = if font.is_null() {
        null_mut()
    } else {
        SelectObject(dc, font)
    };
    let mut text = vec![0u16; GetWindowTextLengthW(item.hwndItem).max(0) as usize + 1];
    let len = GetWindowTextW(item.hwndItem, text.as_mut_ptr(), text.len() as i32);
    let flags = DT_LEFT | DT_NOPREFIX | DT_WORDBREAK;
    let composited = glass
        && composited_text(
            item.hwndItem,
            dc,
            text.as_ptr(),
            len,
            &item.rcItem,
            flags,
            s.text,
        );
    if !composited {
        FillRect(dc, &item.rcItem, s.panel);
        SetTextColor(dc, s.text);
        SetBkMode(dc, TRANSPARENT as i32);
        let mut rect = item.rcItem;
        outlined_text(item.hwndItem, dc, text.as_ptr(), len, &mut rect, flags);
    }
    if !old.is_null() {
        SelectObject(dc, old);
    }
    if buffer != 0 {
        if !composited {
            BufferedPaintSetAlpha(buffer, null(), 255);
        }
        EndBufferedPaint(buffer, 1);
    }
}

fn active_marker_rect(area: RECT, dpi: u32) -> RECT {
    let px = |v: f64| (v * dpi.max(96) as f64 / 96.).round() as i32;
    RECT {
        left: area.left + px(3.),
        top: area.top + px(8.),
        right: area.left + px(7.),
        bottom: area.bottom - px(8.),
    }
}
unsafe fn draw_active_marker(dc: HDC, rect: RECT, accent: HBRUSH) {
    FillRect(dc, &rect, accent);
    FrameRect(dc, &rect, GetStockObject(BLACK_BRUSH) as HBRUSH);
}

/// Opaque views must erase even during a reentrant layout: never validate a paint region without drawing.
pub unsafe fn background_brush(owner: HWND) -> HBRUSH {
    let ptr = GetPropW(owner, PROPERTY) as *const RefCell<Surface>;
    if !ptr.is_null() {
        if let Ok(s) = (*ptr).try_borrow() {
            return s.panel;
        }
    }
    GetSysColorBrush(COLOR_WINDOW)
}
pub unsafe fn paint_solid(h: HWND, palette_owner: HWND, msg: u32, w: WPARAM) -> Option<LRESULT> {
    if !matches!(msg, WM_PAINT | WM_ERASEBKGND) {
        return None;
    }
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    if msg == WM_ERASEBKGND {
        if w != 0 {
            FillRect(w as HDC, &r, background_brush(palette_owner));
        }
        return Some(1);
    }
    let mut ps = std::mem::zeroed();
    let dc = BeginPaint(h, &mut ps);
    FillRect(dc, &r, background_brush(palette_owner));
    EndPaint(h, &ps);
    Some(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn translucent_background_keeps_color_and_alpha_together_across_child_clips() {
        unsafe {
            BufferedPaintInit();
            let dc = CreateCompatibleDC(null_mut());
            let area = RECT {
                left: 10,
                top: 20,
                right: 90,
                bottom: 100,
            };
            let mut buffer_dc = null_mut();
            let buffer = BeginBufferedPaint(dc, &area, BPBF_TOPDOWNDIB, null(), &mut buffer_dc);
            assert_ne!(buffer, 0);
            FillRect(buffer_dc, &area, GetStockObject(BLACK_BRUSH) as HBRUSH);
            BufferedPaintSetAlpha(buffer, null(), 0);
            ExcludeClipRect(buffer_dc, 16, 30, 40, 58);
            let background = crate::panel_background::Background {
                color: 0x80a0c0,
                opacity: 40,
            };
            draw_alpha_fill(buffer_dc, buffer, area, background);
            let mut bits = null_mut();
            let mut stride = 0;
            assert!(GetBufferedPaintBits(buffer, &mut bits, &mut stride) >= 0);
            let [red, green, blue, alpha] = background.premultiplied();
            for y in 0..80 {
                for x in 0..80 {
                    let p = *bits.offset((y * stride + x) as isize);
                    assert_eq!(
                        [p.rgbRed, p.rgbGreen, p.rgbBlue, p.rgbReserved],
                        [red, green, blue, alpha],
                        "x={x}, y={y}"
                    );
                }
            }
            EndBufferedPaint(buffer, 0);
            DeleteDC(dc);
            BufferedPaintUnInit();
        }
    }

    #[test]
    fn scrolled_icon_alpha_stays_out_of_the_fixed_toolbar_after_clip_is_restored() {
        unsafe {
            BufferedPaintInit();
            for scale in [1., 1.5, 2.25] {
                let px = |n: f64| (n * scale).round() as i32;
                let width = px(80.);
                let height = px(160.);
                let header = px(76.);
                let icon_height = px(28.);
                let dc = CreateCompatibleDC(null_mut());
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut raw = null_mut();
                let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
                assert!(!bitmap.is_null());
                let old = SelectObject(dc, bitmap);
                for top in [
                    header - icon_height / 2,
                    header - icon_height - 1,
                    height - icon_height / 2,
                ] {
                    let area = RECT {
                        left: 0,
                        top: 0,
                        right: width,
                        bottom: height,
                    };
                    let mut buffer_dc = null_mut();
                    let buffer =
                        BeginBufferedPaint(dc, &area, BPBF_TOPDOWNDIB, null(), &mut buffer_dc);
                    assert_ne!(buffer, 0);
                    FillRect(buffer_dc, &area, GetStockObject(BLACK_BRUSH) as HBRUSH);
                    BufferedPaintSetAlpha(buffer, null(), 0);
                    let saved = SaveDC(buffer_dc);
                    IntersectClipRect(buffer_dc, 0, header, width, height);
                    let icon = RECT {
                        left: px(7.),
                        top,
                        right: px(35.),
                        bottom: top + icon_height,
                    };
                    FillRect(buffer_dc, &icon, GetStockObject(WHITE_BRUSH) as HBRUSH);
                    let mut regions = Vec::new();
                    record_opaque_region(buffer_dc, icon, &mut regions);
                    RestoreDC(buffer_dc, saved);
                    apply_opaque_regions(buffer, &regions);
                    let mut bits = null_mut();
                    let mut stride = 0;
                    assert!(GetBufferedPaintBits(buffer, &mut bits, &mut stride) >= 0);
                    assert!(!bits.is_null());
                    for y in 0..height {
                        let actual = (*bits.offset((y * stride + px(8.)) as isize)).rgbReserved;
                        let visible =
                            y >= header && y >= top && y < height && y < top + icon_height;
                        assert_eq!(
                            actual,
                            if visible { 255 } else { 0 },
                            "scale={scale}, icon_top={top}, y={y}"
                        );
                    }
                    EndBufferedPaint(buffer, 0);
                }
                SelectObject(dc, old);
                DeleteObject(bitmap);
                DeleteDC(dc);
            }
            BufferedPaintUnInit();
        }
    }

    #[test]
    fn styling_preserves_native_checkbox_radio_and_group_semantics() {
        unsafe {
            for kind in [
                BS_CHECKBOX,
                BS_AUTOCHECKBOX,
                BS_3STATE,
                BS_AUTO3STATE,
                BS_RADIOBUTTON,
                BS_AUTORADIOBUTTON,
                BS_GROUPBOX,
            ] {
                let h = CreateWindowExW(
                    0,
                    windows_sys::core::w!("BUTTON"),
                    windows_sys::core::w!("test"),
                    WS_POPUP | kind as u32,
                    0,
                    0,
                    100,
                    30,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                assert!(!h.is_null());
                style_button(h);
                assert_eq!(
                    GetWindowLongPtrW(h, GWL_STYLE) as u32 & BS_TYPEMASK as u32,
                    kind as u32
                );
                DestroyWindow(h);
            }
        }
    }
    use super::*;
    #[test]
    fn active_rail_keeps_marker_without_outer_square_even_with_keyboard_focus() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                0,
                0,
                0,
                160,
                180,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            let button = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("Group").as_ptr(),
                WS_CHILD | BS_OWNERDRAW as u32,
                0,
                0,
                160,
                180,
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!owner.is_null() && !button.is_null());
            SetPropW(
                button,
                windows_sys::core::w!("StageManager.Rail"),
                2usize as HANDLE,
            );
            SetPropW(
                button,
                windows_sys::core::w!("StageManager.GroupIcon"),
                1usize as HANDLE,
            );
            SetPropW(
                button,
                windows_sys::core::w!("StageManager.RailActive"),
                1usize as HANDLE,
            );
            let surface = RefCell::new(Surface::new(false));
            SetPropW(owner, PROPERTY, &surface as *const RefCell<Surface> as _);
            let dc = CreateCompatibleDC(null_mut());
            let bitmap = CreateBitmap(160, 180, 1, 32, null());
            assert!(!dc.is_null() && !bitmap.is_null());
            let old = SelectObject(dc, bitmap);
            let rect = RECT {
                left: 0,
                top: 0,
                right: 160,
                bottom: 180,
            };
            for state in [0, ODS_FOCUS, ODS_FOCUS | ODS_NOFOCUSRECT] {
                let item = DRAWITEMSTRUCT {
                    CtlType: ODT_BUTTON,
                    CtlID: crate::controls::APP_TOGGLE as u32,
                    itemState: state,
                    hwndItem: button,
                    hDC: dc,
                    rcItem: rect,
                    ..Default::default()
                };
                assert_eq!(
                    handle(owner, WM_DRAWITEM, 0, &item as *const _ as isize),
                    Some(1)
                );
                GdiFlush();
                let panel = brush_color(surface.borrow().panel);
                for (x, y) in [(0, 0), (159, 0), (0, 179), (159, 179)] {
                    assert_eq!(
                        GetPixel(dc, x, y),
                        panel,
                        "outer square for focus state {state}"
                    );
                }
                let marker = active_marker_rect(rect, GetDpiForWindow(button).max(96));
                assert_eq!(
                    GetPixel(dc, marker.left + 1, marker.top + 1),
                    brush_color(surface.borrow().accent)
                );
            }
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            RemovePropW(owner, PROPERTY);
            DestroyWindow(owner);
        }
    }

    #[test]
    fn flyout_child_text_has_light_and_dark_outline_pixels_including_selected_rows() {
        unsafe {
            BufferedPaintInit();
            let owner = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                windows_sys::core::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                260,
                80,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!owner.is_null());
            let list = CreateWindowExW(
                0,
                windows_sys::core::w!("LISTBOX"),
                null(),
                WS_CHILD | LBS_HASSTRINGS as u32,
                0,
                0,
                260,
                80,
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!list.is_null());
            SendMessageW(
                list,
                LB_ADDSTRING,
                0,
                wide("Visible window title").as_ptr() as isize,
            );
            SendMessageW(
                list,
                WM_SETFONT,
                GetStockObject(DEFAULT_GUI_FONT) as usize,
                0,
            );
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: 260,
                    biHeight: -32,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bitmap.is_null());
            let old = SelectObject(dc, bitmap);
            std::ptr::write_bytes(bits as *mut u8, 0, 260 * 32 * 4);
            let surface = RefCell::new(Surface::new(false));
            surface.borrow_mut().glass = true;
            surface.borrow_mut().high_contrast = false;
            SetPropW(owner, PROPERTY, &surface as *const RefCell<Surface> as _);
            assert!(
                text_outline_enabled(list),
                "child controls inherit the flyout outline"
            );
            let label = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                wide("Flyout footer").as_ptr(),
                WS_CHILD,
                0,
                0,
                260,
                32,
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            let button = CreateWindowExW(
                0,
                windows_sys::core::w!("BUTTON"),
                wide("Open only").as_ptr(),
                WS_CHILD | BS_OWNERDRAW as u32,
                0,
                0,
                260,
                32,
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            for child in [label, button] {
                SendMessageW(
                    child,
                    WM_SETFONT,
                    GetStockObject(DEFAULT_GUI_FONT) as usize,
                    0,
                );
            }
            for color in [0, 0x00ffffff] {
                surface.borrow_mut().text = color;
                surface.borrow_mut().selection = color;
                for (kind, child, state) in [
                    (ODT_LISTBOX, list, 0),
                    (ODT_LISTBOX, list, ODS_SELECTED),
                    (ODT_STATIC, label, 0),
                    (ODT_BUTTON, button, 0),
                    (ODT_BUTTON, button, ODS_SELECTED),
                    (ODT_BUTTON, button, ODS_DISABLED),
                ] {
                    let item = DRAWITEMSTRUCT {
                        CtlID: if kind == ODT_BUTTON {
                            crate::controls::SHOW_DESKTOP as u32
                        } else {
                            0
                        },
                        CtlType: kind,
                        itemID: 0,
                        itemState: state,
                        hwndItem: child,
                        hDC: dc,
                        rcItem: RECT {
                            left: 0,
                            top: 0,
                            right: 260,
                            bottom: 32,
                        },
                        ..Default::default()
                    };
                    std::ptr::write_bytes(bits as *mut u8, 0, 260 * 32 * 4);
                    assert_eq!(
                        handle(owner, WM_DRAWITEM, 0, &item as *const _ as isize),
                        Some(1)
                    );
                    GdiFlush();
                    let pixels = std::slice::from_raw_parts(bits as *const u8, 260 * 32 * 4);
                    if state & ODS_DISABLED != 0 && kind == ODT_BUTTON {
                        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
                        assert!(
                            pixels.as_chunks::<4>().0.iter().all(|p| p[3] <= 160),
                            "disabled action and halo must be dimmed"
                        );
                        continue;
                    }
                    let opaque = |p: &&[u8; 4]| p[3] == 255;
                    assert!(
                        pixels
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .filter(opaque)
                            .any(|p| p[0] < 32 && p[1] < 32 && p[2] < 32),
                        "missing dark glyph/outline for kind {kind}, state {state}, color {color}"
                    );
                    assert!(
                        pixels
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .filter(opaque)
                            .any(|p| p[0] > 223 && p[1] > 223 && p[2] > 223),
                        "missing light glyph/outline for kind {kind}, state {state}, color {color}"
                    );
                }
            }
            let mut prior = Vec::new();
            for enabled in [false, true] {
                if enabled {
                    SetPropW(
                        button,
                        windows_sys::core::w!("StageManager.AutoHideEnabled"),
                        1usize as HANDLE,
                    );
                }
                let item = DRAWITEMSTRUCT {
                    CtlType: ODT_BUTTON,
                    CtlID: crate::controls::SIDEBAR_AUTO_HIDE as u32,
                    hwndItem: button,
                    hDC: dc,
                    rcItem: RECT {
                        left: 0,
                        top: 0,
                        right: 260,
                        bottom: 32,
                    },
                    ..Default::default()
                };
                std::ptr::write_bytes(bits as *mut u8, 0, 260 * 32 * 4);
                assert_eq!(
                    handle(owner, WM_DRAWITEM, 0, &item as *const _ as isize),
                    Some(1)
                );
                GdiFlush();
                let pixels = std::slice::from_raw_parts(bits as *const u8, 260 * 32 * 4);
                assert!(
                    pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0),
                    "toggle background must remain clear"
                );
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] == 255 && p[0] > 223 && p[1] > 223 && p[2] > 223),
                    "toggle must have visible white strokes"
                );
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] == 255 && p[0] < 32 && p[1] < 32 && p[2] < 32),
                    "toggle must have a dark halo"
                );
                if enabled {
                    assert_ne!(pixels, prior.as_slice(), "on/off icons must differ");
                } else {
                    prior = pixels.to_vec();
                }
            }
            // Both Menu button widths use the same drawn icon, retaining a clear background.
            for width in [24, 50] {
                let item = DRAWITEMSTRUCT {
                    CtlType: ODT_BUTTON,
                    CtlID: crate::controls::DIAGNOSTICS as u32,
                    hwndItem: button,
                    hDC: dc,
                    rcItem: RECT {
                        left: 0,
                        top: 0,
                        right: width,
                        bottom: 28,
                    },
                    ..Default::default()
                };
                std::ptr::write_bytes(bits as *mut u8, 0, 260 * 32 * 4);
                assert_eq!(
                    handle(owner, WM_DRAWITEM, 0, &item as *const _ as isize),
                    Some(1)
                );
                GdiFlush();
                let pixels = std::slice::from_raw_parts(bits as *const u8, 260 * 32 * 4);
                assert!(pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[3] == 255 && p[0] > 223 && p[1] > 223 && p[2] > 223));
                assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
            }
            // The hint is one physical pixel wide, with valid premultiplied alpha.
            std::ptr::write_bytes(bits as *mut u8, 0, 260 * 32 * 4);
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 7,
                bottom: 32,
            };
            let mut edge_dc = null_mut();
            let edge_buffer =
                BeginBufferedPaint(dc, &bounds, BPBF_TOPDOWNDIB, null(), &mut edge_dc);
            assert_ne!(edge_buffer, 0);
            FillRect(edge_dc, &bounds, GetStockObject(BLACK_BRUSH) as HBRUSH);
            BufferedPaintSetAlpha(edge_buffer, null(), 0);
            draw_edge_hint(edge_dc, edge_buffer, bounds, false, rgb(128, 128, 128));
            EndBufferedPaint(edge_buffer, 1);
            GdiFlush();
            let pixels = std::slice::from_raw_parts(bits as *const u8, 260 * 32 * 4);
            for row in pixels.chunks(260 * 4) {
                assert_eq!(&row[..4], &[48, 48, 48, 96]);
                assert!(row[4..7 * 4].as_chunks::<4>().0.iter().all(|p| p[3] == 0));
            }
            for opacity in [0, 40, 100] {
                let background = crate::panel_background::Background {
                    color: 0x123456,
                    opacity,
                };
                {
                    let mut s = surface.borrow_mut();
                    s.sidebar = true;
                    s.custom_background = Some(background);
                }
                std::ptr::write_bytes(bits as *mut u8, 0, 260 * 32 * 4);
                let item = DRAWITEMSTRUCT {
                    CtlType: ODT_BUTTON,
                    CtlID: crate::controls::DIAGNOSTICS as u32,
                    hwndItem: button,
                    hDC: dc,
                    rcItem: RECT {
                        left: 0,
                        top: 0,
                        right: 260,
                        bottom: 32,
                    },
                    ..Default::default()
                };
                assert_eq!(
                    handle(owner, WM_DRAWITEM, 0, &item as *const _ as isize),
                    Some(1)
                );
                GdiFlush();
                let pixels = std::slice::from_raw_parts(bits as *const u8, 260 * 32 * 4);
                let [r, g, b, a] = background.premultiplied();
                assert_eq!(
                    &pixels[..4],
                    &[b, g, r, a],
                    "toolbar background must retain its configured opacity"
                );
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] == 255 && p[0] > 223 && p[1] > 223 && p[2] > 223),
                    "icon strokes stay opaque"
                );
            }
            surface.borrow_mut().high_contrast = true;
            assert!(!text_outline_enabled(list));
            RemovePropW(owner, PROPERTY);
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            DestroyWindow(owner);
            BufferedPaintUnInit();
        }
    }
    #[test]
    fn backdrop_respects_accessibility_energy_and_remote_preferences() {
        assert!(allow_backdrop(false, true, false, false));
        assert!(!allow_backdrop(true, true, false, false));
        assert!(!allow_backdrop(false, false, false, false));
        assert!(!allow_backdrop(false, true, true, false));
        assert!(!allow_backdrop(false, true, false, true));
    }
}
