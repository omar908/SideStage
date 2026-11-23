//! Native card chrome: owned icon copies and per-source removal controls.
use crate::{
    controls::{CARD_MENU, CARD_REMOVE},
    platform::{self, wide},
};
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT_CARD_TOKEN: AtomicU64 = AtomicU64::new(1);
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::QueryFullProcessImageNameW},
    UI::WindowsAndMessaging::*,
};
pub struct Chrome {
    pub button: HWND,
    pub token: u64,
    owner: HWND,
    icon: HICON,
    pub app_name: String,
    pub app_key: String,
    pub menu: crate::sections::Button,
}
impl Chrome {
    pub unsafe fn new(owner: HWND, source: HWND, font: HFONT) -> Result<Self, String> {
        let menu = crate::sections::Button::new(owner, CARD_MENU, "…", font)?;
        let button = CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            wide("Remove").as_ptr(),
            WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            0,
            0,
            0,
            owner,
            CARD_REMOVE as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if button.is_null() {
            return Err(platform::err("Create card removal button"));
        }
        SendMessageW(button, WM_SETFONT, font as usize, 0);
        let icon = copy_window_icon(source);
        let (app_name, app_key) = platform::process(platform::pid(source))
            .ok()
            .and_then(|p| {
                let mut text = vec![0u16; 32768];
                let mut count = text.len() as u32;
                if QueryFullProcessImageNameW(p.0, 0, text.as_mut_ptr(), &mut count) == 0 {
                    return None;
                }
                let name = String::from_utf16_lossy(&text[..count as usize]);
                std::path::Path::new(&name)
                    .file_stem()
                    .map(|s| (s.to_string_lossy().into_owned(), name.to_lowercase()))
            })
            .unwrap_or_else(|| {
                (
                    "Application".into(),
                    format!("pid:{}", platform::pid(source)),
                )
            });
        Ok(Self {
            button,
            token: NEXT_CARD_TOKEN.fetch_add(1, Ordering::Relaxed),
            owner,
            icon,
            app_name,
            app_key,
            menu,
        })
    }
    pub unsafe fn layout(&self, area: [i32; 4], viewport: [i32; 4]) {
        let visible = area[1] >= viewport[1] && area[3] <= viewport[3] && area[2] > area[0];
        if visible {
            MoveWindow(
                self.button,
                area[0],
                area[1],
                area[2] - area[0],
                area[3] - area[1],
                1,
            );
        }
        ShowWindow(self.button, if visible { SW_SHOWNA } else { SW_HIDE });
    }
    pub fn icon_handle(&self) -> HICON {
        self.icon
    }
    pub unsafe fn draw_icon(&self, dc: HDC, x: i32, y: i32, size: i32) {
        if !self.icon.is_null() {
            DrawIconEx(dc, x, y, self.icon, size, size, 0, null_mut(), DI_NORMAL);
        }
    }
}
impl Drop for Chrome {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.button) != 0 && GetParent(self.button) == self.owner {
                DestroyWindow(self.button);
            }
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
    }
}

/// Returns an owned copy; the caller must destroy it.
pub unsafe fn copy_window_icon(source: HWND) -> HICON {
    let mut shared = null_mut();
    for kind in [ICON_BIG, ICON_SMALL2] {
        let mut result = 0;
        SendMessageTimeoutW(
            source,
            WM_GETICON,
            kind as usize,
            96,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            75,
            &mut result,
        );
        if result != 0 {
            shared = result as HICON;
            break;
        }
    }
    if shared.is_null() {
        shared = GetClassLongPtrW(source, GCLP_HICON) as HICON;
    }
    if shared.is_null() {
        shared = GetClassLongPtrW(source, GCLP_HICONSM) as HICON;
    }
    if shared.is_null() {
        shared = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    CopyIcon(shared)
}
