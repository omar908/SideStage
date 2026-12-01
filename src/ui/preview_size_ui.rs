//! Menu adapter for independent overlay size preferences. Native dialogs hold no App borrow.
use super::*;
use crate::preview_size::{self, Kind};
const PRESETS: [u16; 7] = [50, 75, 100, 125, 150, 175, 200];
const HOVER: usize = 140;
const FLYOUT: usize = 150;
fn choice(id: usize) -> Option<(Kind, Option<u16>)> {
    for (base, kind) in [(HOVER, Kind::Hover), (FLYOUT, Kind::Flyout)] {
        if let Some(offset) = id.checked_sub(base) {
            if offset < PRESETS.len() {
                return Some((kind, Some(PRESETS[offset])));
            }
            if offset == PRESETS.len() {
                return Some((kind, None));
            }
        }
    }
    None
}
pub(super) fn handles(id: usize) -> bool {
    choice(id).is_some()
}
pub(super) unsafe fn choose(ptr: *const RefCell<App>, owner: HWND, id: usize) {
    let Some((kind, preset)) = choice(id) else {
        return;
    };
    let percent = if let Some(p) = preset {
        Some(p)
    } else {
        let initial = {
            let Ok(mut app) = (*ptr).try_borrow_mut() else {
                return;
            };
            app.reveal_panel();
            app.preview_sizes.get(kind).to_string()
        };
        SetPropW(
            owner,
            windows_sys::core::w!("StageManager.MenuOpen"),
            1usize as HANDLE,
        );
        let title = match kind {
            Kind::Hover => "Hover preview size",
            Kind::Flyout => "Window overview size",
        };
        let answer=crate::dialogs::text_prompt(
            owner,title,&initial,None,"Size as a percentage",
            Some("50–200%. 100% keeps the standard size. Windows scaling applies; available monitor space limits the result."),
            Some(|v|preview_size::parse(v).map(|_|())),
        );
        RemovePropW(owner, windows_sys::core::w!("StageManager.MenuOpen"));
        match answer {
            Ok(Some(answer)) => preview_size::parse(&answer.name).ok(),
            Ok(None) => None,
            Err(error) => {
                if let Ok(mut app) = (*ptr).try_borrow_mut() {
                    app.show_error(error);
                }
                None
            }
        }
    };
    if let Ok(mut app) = (*ptr).try_borrow_mut() {
        app.auto_hide.hold_open();
        if let Some(percent) = percent {
            app.run_setting(match kind {
                Kind::Hover => crate::settings_model::Change::HoverSize(percent),
                Kind::Flyout => crate::settings_model::Change::FlyoutSize(percent),
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_menu_command_maps_to_only_its_own_setting() {
        for (base, kind) in [(HOVER, Kind::Hover), (FLYOUT, Kind::Flyout)] {
            for (i, p) in PRESETS.into_iter().enumerate() {
                assert_eq!(choice(base + i), Some((kind, Some(p))));
            }
            assert_eq!(choice(base + 7), Some((kind, None)));
        }
        for id in [0, 139, 148, 149, 158, 1000] {
            assert!(!handles(id));
        }
    }
}
