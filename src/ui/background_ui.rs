//! Sidebar appearance edits reuse the validated native prompt and preferences.
use super::*;
pub(super) unsafe fn edit(ptr: *const RefCell<App>, owner: HWND, color: bool) {
    use crate::panel_background::Background;
    let current = {
        let Ok(mut app) = (*ptr).try_borrow_mut() else {
            return;
        };
        app.cancel_peek();
        app.reveal_panel();
        app.background.unwrap_or(Background {
            color: 0x202020,
            opacity: 25,
        })
    };
    SetPropW(
        owner,
        windows_sys::core::w!("StageManager.MenuOpen"),
        1usize as HANDLE,
    );
    let initial = if color {
        current.hex()
    } else {
        current.opacity.to_string()
    };
    let result = if color {
        crate::dialogs::text_prompt(
            owner,
            "Sidebar background color",
            &initial,
            None,
            "Hex color",
            Some("Enter #RRGGBB, for example #202020 or #FFFFFF."),
            Some(|s| Background::parse_color(s).map(|_| ())),
        )
    } else {
        crate::dialogs::text_prompt(
            owner,
            "Sidebar background opacity",
            &initial,
            None,
            "Opacity (%)",
            Some("0 is transparent; 100 is solid. Previews and text stay opaque."),
            Some(|s| Background::parse_opacity(s).map(|_| ())),
        )
    };
    RemovePropW(owner, windows_sys::core::w!("StageManager.MenuOpen"));
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        app.auto_hide.hold_open();
        match result {
            Ok(Some(answer)) => {
                let background = if color {
                    Background {
                        color: Background::parse_color(&answer.name).unwrap_or(current.color),
                        ..current
                    }
                } else {
                    Background {
                        opacity: Background::parse_opacity(&answer.name).unwrap_or(current.opacity),
                        ..current
                    }
                };
                app.background = Some(background);
                app.visuals.set_sidebar_background(app.background);
                app.save_preferences();
                app.layout();
            }
            Ok(None) => {}
            Err(e) => app.show_error(e),
        }
    }
}
