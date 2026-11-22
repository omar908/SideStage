//! Native group/app section controls; their handles identify the action target.
use crate::{
    controls::*,
    platform::{self, wide},
};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::HFONT, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
pub struct Button {
    pub handle: HWND,
    owner: HWND,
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
        crate::appearance::style_button(h);
        SendMessageW(h, WM_SETFONT, font as usize, 0);
        Ok(Self { handle: h, owner })
    }
    pub unsafe fn label(&self, label: &str) {
        let label = label.replace('&', "&&");
        let mut text = vec![0; GetWindowTextLengthW(self.handle).max(0) as usize + 1];
        let n = GetWindowTextW(self.handle, text.as_mut_ptr(), text.len() as i32);
        if String::from_utf16_lossy(&text[..n.max(0) as usize]) != label {
            SetWindowTextW(self.handle, wide(&label).as_ptr());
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
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.handle, SW_HIDE);
    }
}
impl Drop for Button {
    fn drop(&mut self) {
        unsafe {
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
