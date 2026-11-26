//! Native group/app section controls; their handles identify the action target.
use crate::{
    controls::*,
    platform::{self, wide},
};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{InvalidateRect, MapWindowPoints, HFONT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::*,
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::IsWindowEnabled,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
pub const GROUP_DRAG_BEGIN: u32 = WM_APP + 25;
pub struct Button {
    pub handle: HWND,
    owner: HWND,
    rail_icon: Cell<(u64, HICON)>,
    tooltip: HWND,
    tip_text: RefCell<Vec<u16>>,
    tip_title: RefCell<Vec<u16>>,
    tip_dpi: Cell<u32>,
}
impl Button {
    pub unsafe fn new(owner: HWND, id: usize, label: &str, font: HFONT) -> Result<Self, String> {
        let h = CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            wide(label).as_ptr(),
            WS_CHILD
                | WS_TABSTOP
                | BS_PUSHBUTTON as u32
                | if id == APP_TOGGLE {
                    (BS_FLAT | BS_LEFT) as u32
                } else {
                    0
                },
            0,
            0,
            0,
            0,
            owner,
            id as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            return Err(platform::err("Create group control"));
        }
        if id == APP_TOGGLE
            && SetWindowSubclass(h, Some(group_drag_button), APP_TOGGLE, owner as usize) == 0
        {
            DestroyWindow(h);
            return Err(platform::err("Bind group dragging"));
        }
        crate::appearance::style_button(h);
        SendMessageW(h, WM_SETFONT, font as usize, 0);
        static COMMON_CONTROLS: std::sync::Once = std::sync::Once::new();
        COMMON_CONTROLS.call_once(|| {
            let init = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_WIN95_CLASSES,
            };
            InitCommonControlsEx(&init);
        });
        let tooltip = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            windows_sys::core::w!("tooltips_class32"),
            null(),
            WS_POPUP
                | TTS_ALWAYSTIP
                | TTS_NOPREFIX
                | if id == APP_TOGGLE { TTS_BALLOON } else { 0 },
            0,
            0,
            0,
            0,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        let text = wide(label);
        if !tooltip.is_null() {
            // V2 size also works without a version-6 common-controls manifest.
            let info = TTTOOLINFOW {
                cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
                uFlags: TTF_IDISHWND | TTF_SUBCLASS,
                hwnd: owner,
                uId: h as usize,
                lpszText: text.as_ptr() as _,
                ..Default::default()
            };
            SendMessageW(tooltip, TTM_ADDTOOLW, 0, &info as *const _ as isize);
            if matches!(id, SHOW_DESKTOP | VIEW_DESKTOP) {
                let rect_tool = TTTOOLINFOW {
                    uFlags: TTF_SUBCLASS,
                    uId: h as usize + 1,
                    ..info
                };
                SendMessageW(tooltip, TTM_ADDTOOLW, 0, &rect_tool as *const _ as isize);
                SendMessageW(tooltip, TTM_SETMAXTIPWIDTH, 0, 320);
            }
        }
        Ok(Self {
            handle: h,
            owner,
            rail_icon: Cell::new((0, null_mut())),
            tooltip,
            tip_text: RefCell::new(text),
            tip_title: RefCell::new(Vec::new()),
            tip_dpi: Cell::new(0),
        })
    }
    pub unsafe fn label(&self, label: &str) {
        let label = label.replace('&', "&&");
        let mut text = vec![0; GetWindowTextLengthW(self.handle).max(0) as usize + 1];
        let n = GetWindowTextW(self.handle, text.as_mut_ptr(), text.len() as i32);
        if String::from_utf16_lossy(&text[..n.max(0) as usize]) != label {
            SetWindowTextW(self.handle, wide(&label).as_ptr());
            self.hint(&label.replace("&&", "&"));
        }
    }
    pub unsafe fn hint(&self, hint: &str) {
        let text = wide(hint);
        if *self.tip_text.borrow() != text {
            if !self.tooltip.is_null() {
                for id in [self.handle as usize, self.handle as usize + 1] {
                    if id != self.handle as usize
                        && !matches!(
                            GetDlgCtrlID(self.handle) as usize,
                            SHOW_DESKTOP | VIEW_DESKTOP
                        )
                    {
                        continue;
                    }
                    let info = TTTOOLINFOW {
                        cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
                        hwnd: self.owner,
                        uFlags: if id == self.handle as usize {
                            TTF_IDISHWND | TTF_SUBCLASS
                        } else {
                            TTF_SUBCLASS
                        },
                        uId: id,
                        lpszText: text.as_ptr() as _,
                        ..Default::default()
                    };
                    SendMessageW(
                        self.tooltip,
                        TTM_UPDATETIPTEXTW,
                        0,
                        &info as *const _ as isize,
                    );
                }
            }
            *self.tip_text.borrow_mut() = text;
        }
        self.refresh_disabled_hint();
    }
    /// Stable native title/body infotip, configured once per DPI to avoid hover flicker.
    pub unsafe fn group_hint(&self, title: &str, body: &str) {
        self.hint(body);
        if self.tooltip.is_null() {
            return;
        }
        let title = wide(title);
        if *self.tip_title.borrow() != title {
            SendMessageW(self.tooltip, TTM_SETTITLEW, 0, title.as_ptr() as isize);
            *self.tip_title.borrow_mut() = title;
        }
        let dpi = GetDpiForWindow(self.handle).max(96);
        if self.tip_dpi.replace(dpi) != dpi {
            SendMessageW(self.tooltip, TTM_SETDELAYTIME, TTDT_INITIAL as usize, 0);
            SendMessageW(self.tooltip, TTM_SETDELAYTIME, TTDT_RESHOW as usize, 0);
            SendMessageW(self.tooltip, TTM_SETDELAYTIME, TTDT_AUTOPOP as usize, 15000);
            SendMessageW(
                self.tooltip,
                TTM_SETMAXTIPWIDTH,
                0,
                (320. * dpi as f64 / 96.).round() as isize,
            );
            let p = (10. * dpi as f64 / 96.).round() as i32;
            let margin = RECT {
                left: p,
                top: p,
                right: p,
                bottom: p,
            };
            SendMessageW(self.tooltip, TTM_SETMARGIN, 0, &margin as *const _ as isize);
        }
    }
    pub unsafe fn set_hint_active(&self, active: bool) {
        if !self.tooltip.is_null() {
            if !active {
                SendMessageW(self.tooltip, TTM_POP, 0, 0);
            }
            SendMessageW(self.tooltip, TTM_ACTIVATE, usize::from(active), 0);
        }
    }
    unsafe fn refresh_disabled_hint(&self) {
        if self.tooltip.is_null()
            || !matches!(
                GetDlgCtrlID(self.handle) as usize,
                SHOW_DESKTOP | VIEW_DESKTOP
            )
        {
            return;
        }
        // Disabled buttons do not receive mouse messages. A parent-relative tool
        // supplies the same explanation over their visible rectangle instead.
        let mut rect = RECT::default();
        if IsWindowEnabled(self.handle) == 0
            && GetWindowLongPtrW(self.handle, GWL_STYLE) as u32 & WS_VISIBLE != 0
        {
            GetWindowRect(self.handle, &mut rect);
            MapWindowPoints(
                null_mut(),
                self.owner,
                &mut rect as *mut RECT as *mut POINT,
                2,
            );
        }
        let info = TTTOOLINFOW {
            cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
            hwnd: self.owner,
            uId: self.handle as usize + 1,
            rect,
            ..Default::default()
        };
        SendMessageW(
            self.tooltip,
            TTM_NEWTOOLRECTW,
            0,
            &info as *const _ as isize,
        );
    }
    pub unsafe fn rail(&self, source: Option<(u64, HICON)>, count: usize, active: bool) {
        RemovePropW(self.handle, windows_sys::core::w!("StageManager.GroupIcon"));
        let token = source.map(|s| s.0).unwrap_or(0);
        let (old_token, old_icon) = self.rail_icon.get();
        if old_token != token {
            let icon = source.map(|s| CopyIcon(s.1)).unwrap_or(null_mut());
            if icon.is_null() {
                RemovePropW(self.handle, windows_sys::core::w!("StageManager.RailIcon"));
            } else {
                SetPropW(
                    self.handle,
                    windows_sys::core::w!("StageManager.RailIcon"),
                    icon,
                );
            }
            self.rail_icon.set((token, icon));
            if !old_icon.is_null() {
                DestroyIcon(old_icon);
            }
        }
        if source.is_some() {
            SetPropW(
                self.handle,
                windows_sys::core::w!("StageManager.Rail"),
                (count + 1) as HANDLE,
            );
            SetPropW(
                self.handle,
                windows_sys::core::w!("StageManager.RailActive"),
                usize::from(active) as HANDLE,
            );
        } else {
            RemovePropW(self.handle, windows_sys::core::w!("StageManager.Rail"));
            RemovePropW(
                self.handle,
                windows_sys::core::w!("StageManager.RailActive"),
            );
        }
        InvalidateRect(self.handle, null(), 0);
    }
    pub unsafe fn group_rail(&self, enabled: bool, count: usize, active: bool) {
        self.rail(None, 0, active);
        if enabled {
            SetPropW(
                self.handle,
                windows_sys::core::w!("StageManager.GroupIcon"),
                1usize as HANDLE,
            );
            SetPropW(
                self.handle,
                windows_sys::core::w!("StageManager.Rail"),
                (count + 1) as HANDLE,
            );
            SetPropW(
                self.handle,
                windows_sys::core::w!("StageManager.RailActive"),
                usize::from(active) as HANDLE,
            );
        }
    }
    pub unsafe fn font(&self, font: HFONT) {
        SendMessageW(self.handle, WM_SETFONT, font as usize, 1);
    }
    pub unsafe fn layout(&self, a: [i32; 4], v: [i32; 4]) {
        let visible = a[1] >= v[1] && a[3] <= v[3] && a[2] > a[0];
        if visible {
            MoveWindow(self.handle, a[0], a[1], a[2] - a[0], a[3] - a[1], 1);
        }
        ShowWindow(self.handle, if visible { SW_SHOWNA } else { SW_HIDE });
        self.refresh_disabled_hint();
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.handle, SW_HIDE);
    }
}
impl Drop for Button {
    fn drop(&mut self) {
        unsafe {
            if !self.tooltip.is_null() {
                DestroyWindow(self.tooltip);
            }
            if !self.rail_icon.get().1.is_null() {
                DestroyIcon(self.rail_icon.get().1);
            }
            if IsWindow(self.handle) != 0 && GetParent(self.handle) == self.owner {
                DestroyWindow(self.handle);
            }
        }
    }
}
pub struct Group {
    pub toggle: Button,
    pub activate: Button,
    pub park: Button,
    pub menu: Button,
}
impl Group {
    pub unsafe fn new(owner: HWND, font: HFONT) -> Result<Self, String> {
        Ok(Self {
            toggle: Button::new(owner, GROUP_TOGGLE, "", font)?,
            activate: Button::new(owner, GROUP_ACTIVATE, "Activate", font)?,
            park: Button::new(owner, GROUP_PARK, "Park group", font)?,
            menu: Button::new(owner, GROUP_MENU, "…", font)?,
        })
    }
    pub unsafe fn hide(&self) {
        for b in [&self.toggle, &self.activate, &self.park, &self.menu] {
            b.hide();
        }
    }
    pub unsafe fn font(&self, font: HFONT) {
        for b in [&self.toggle, &self.activate, &self.park, &self.menu] {
            b.font(font);
        }
    }
}

unsafe extern "system" fn group_drag_button(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    owner: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(group_drag_button), id);
    }
    if msg == WM_LBUTTONDOWN && SendMessageW(owner as HWND, GROUP_DRAG_BEGIN, h as usize, 0) != 0 {
        return 0;
    }
    DefSubclassProc(h, msg, w, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn group_infotip_has_immediate_delays_and_stable_title_body_configuration() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                0,
                0,
                0,
                400,
                200,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let button = Button::new(owner, APP_TOGGLE, "Workspace", null_mut()).unwrap();
            for _ in 0..3 {
                button.group_hint(
                    "Research",
                    "3 windows available\nClick to open · Drag to reorder",
                );
            }
            assert_eq!(
                SendMessageW(button.tooltip, TTM_GETDELAYTIME, TTDT_INITIAL as usize, 0),
                0
            );
            assert_eq!(
                SendMessageW(button.tooltip, TTM_GETDELAYTIME, TTDT_RESHOW as usize, 0),
                0
            );
            assert_ne!(
                GetWindowLongPtrW(button.tooltip, GWL_STYLE) as u32 & TTS_BALLOON,
                0
            );
            // SETTITLE is supported without a v6 manifest; GETTITLE is not on that control version.
            assert_ne!(
                SendMessageW(
                    button.tooltip,
                    TTM_SETTITLEW,
                    0,
                    wide("Research").as_ptr() as isize
                ),
                0
            );
            button.set_hint_active(false);
            button.set_hint_active(true);
            assert_eq!(*button.tip_title.borrow(), wide("Research"));
            assert_eq!(
                *button.tip_text.borrow(),
                wide("3 windows available\nClick to open · Drag to reorder")
            );
            drop(button);
            DestroyWindow(owner);
        }
    }
    #[test]
    fn disabled_action_hint_is_registered_on_the_parent_and_cleared_on_enable() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                300,
                300,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!owner.is_null());
            let button = Button::new(owner, SHOW_DESKTOP, "+ All", null_mut()).unwrap();
            button.layout([6, 44, 90, 72], [0, 0, 300, 300]);
            windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button.handle, 0);
            button.hint("Available when the sidebar is empty.");
            let mut info = TTTOOLINFOW {
                cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
                hwnd: owner,
                uId: button.handle as usize + 1,
                ..Default::default()
            };
            assert_ne!(
                SendMessageW(
                    button.tooltip,
                    TTM_GETTOOLINFOW,
                    0,
                    &mut info as *mut _ as isize
                ),
                0
            );
            assert_eq!(
                [
                    info.rect.left,
                    info.rect.top,
                    info.rect.right,
                    info.rect.bottom
                ],
                [6, 44, 90, 72]
            );
            assert_eq!(info.uFlags & TTF_IDISHWND, 0);
            assert_ne!(info.uFlags & TTF_SUBCLASS, 0);
            let mut text = [0u16; 256];
            info.lpszText = text.as_mut_ptr();
            SendMessageW(
                button.tooltip,
                TTM_GETTEXTW,
                text.len(),
                &mut info as *mut _ as isize,
            );
            let len = text.iter().position(|c| *c == 0).unwrap_or(text.len());
            assert_eq!(
                String::from_utf16_lossy(&text[..len]),
                "Available when the sidebar is empty."
            );
            windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button.handle, 1);
            button.hint("Add all open windows.");
            SendMessageW(
                button.tooltip,
                TTM_GETTOOLINFOW,
                0,
                &mut info as *mut _ as isize,
            );
            assert_eq!(
                [
                    info.rect.left,
                    info.rect.top,
                    info.rect.right,
                    info.rect.bottom
                ],
                [0; 4]
            );
            drop(button);
            DestroyWindow(owner);
        }
    }
    #[test]
    fn rail_keeps_the_same_native_action_caption_and_owns_its_icon() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                300,
                300,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!owner.is_null());
            let button = Button::new(owner, APP_TOGGLE, "", null_mut()).unwrap();
            button.label("Editor & tools · 3 windows");
            let handle = button.handle;
            let icon = LoadIconW(null_mut(), IDI_APPLICATION);
            button.rail(Some((42, icon)), 3, true);
            let copy = GetPropW(handle, windows_sys::core::w!("StageManager.RailIcon"));
            assert!(!copy.is_null());
            assert_ne!(copy, icon);
            assert_eq!(GetDlgCtrlID(handle), APP_TOGGLE as i32);
            assert_eq!(
                GetPropW(handle, windows_sys::core::w!("StageManager.Rail")) as usize,
                4
            );
            assert!(!button.tooltip.is_null());
            let info = TTTOOLINFOW {
                cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
                hwnd: owner,
                uId: handle as usize,
                ..Default::default()
            };
            let mut info = info;
            assert_ne!(
                SendMessageW(
                    button.tooltip,
                    TTM_GETTOOLINFOW,
                    0,
                    &mut info as *mut _ as isize
                ),
                0
            );
            button.rail(None, 3, false);
            assert_eq!(button.handle, handle);
            assert!(GetPropW(handle, windows_sys::core::w!("StageManager.RailIcon")).is_null());
            assert!(GetPropW(handle, windows_sys::core::w!("StageManager.Rail")).is_null());
            let mut label = [0u16; 128];
            let n = GetWindowTextW(handle, label.as_mut_ptr(), 128);
            assert_eq!(
                String::from_utf16_lossy(&label[..n as usize]),
                "Editor && tools · 3 windows"
            );
            drop(button);
            assert_eq!(IsWindow(handle), 0);
            DestroyWindow(owner);
        }
    }
}

#[cfg(test)]
mod group_glyph_tests {
    use super::*;
    #[test]
    fn group_rail_uses_its_own_glyph_without_a_source_icon() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            {
                let button = Button::new(owner, APP_TOGGLE, "Group", null_mut()).unwrap();
                button.group_rail(true, 2, true);
                assert!(!GetPropW(
                    button.handle,
                    windows_sys::core::w!("StageManager.GroupIcon")
                )
                .is_null());
                assert!(GetPropW(
                    button.handle,
                    windows_sys::core::w!("StageManager.RailIcon")
                )
                .is_null());
                assert_eq!(
                    GetPropW(button.handle, windows_sys::core::w!("StageManager.Rail")) as usize,
                    3
                );
                button.rail(None, 0, false);
                assert!(GetPropW(
                    button.handle,
                    windows_sys::core::w!("StageManager.GroupIcon")
                )
                .is_null());
            }
            DestroyWindow(owner);
        }
    }
}
