//! Native sidebar options menu; no App borrow is held while it is open.
use super::*;
pub(super) unsafe fn show(
    h: HWND,
    paused: bool,
    anchor_button: bool,
    mode: crate::sidebar_layout::Mode,
    auto_hide: bool,
    panel: crate::panel_geometry::Options,
    hover_peek: bool,
) {
    use crate::dialogs::Item;
    let items = vec![
        Item::Action(
            AUTO as u32,
            if paused {
                "Resume enrollment"
            } else {
                "Pause enrollment"
            }
            .into(),
            false,
        ),
        Item::Action(SIDEBAR_AUTO_HIDE as u32, "Auto-hide".into(), auto_hide),
        Item::Action(HOVER_PEEK as u32, "Hover peek".into(), hover_peek),
        Item::Submenu(
            "Docking side".into(),
            vec![
                Item::Action(
                    DOCK_LEFT as u32,
                    "Left (default)".into(),
                    panel.side == crate::panel_geometry::Side::Left,
                ),
                Item::Action(
                    DOCK_RIGHT as u32,
                    "Right".into(),
                    panel.side == crate::panel_geometry::Side::Right,
                ),
            ],
        ),
        Item::Submenu(
            "Auto-hide hover target".into(),
            vec![
                Item::Action(
                    TARGET_PIXEL as u32,
                    "Visible line only — 1 physical pixel".into(),
                    panel.target == crate::panel_geometry::Target::VisiblePixel,
                ),
                Item::Action(
                    TARGET_NARROW as u32,
                    "Narrow — 1.5 logical pixels (default)".into(),
                    panel.target == crate::panel_geometry::Target::Narrow,
                ),
                Item::Action(
                    TARGET_STANDARD as u32,
                    "Standard — 3 logical pixels".into(),
                    panel.target == crate::panel_geometry::Target::Standard,
                ),
                Item::Action(
                    TARGET_WIDE as u32,
                    "Wide — 6 logical pixels".into(),
                    panel.target == crate::panel_geometry::Target::Wide,
                ),
                Item::Action(
                    TARGET_CUSTOM as u32,
                    if let crate::panel_geometry::Target::Custom(v) = panel.target {
                        format!("Custom… ({v} logical pixels)")
                    } else {
                        "Custom…".into()
                    },
                    matches!(panel.target, crate::panel_geometry::Target::Custom(_)),
                ),
            ],
        ),
        Item::Submenu(
            "Layout".into(),
            vec![
                Item::Action(
                    SIDEBAR_PREVIEWS as u32,
                    "Preview tiles".into(),
                    mode == crate::sidebar_layout::Mode::Previews,
                ),
                Item::Action(
                    SIDEBAR_ICONS as u32,
                    "Icon rail".into(),
                    mode == crate::sidebar_layout::Mode::Icons,
                ),
            ],
        ),
        if IsWindowEnabled(GetDlgItem(h, SHOW_DESKTOP as i32)) != 0 {
            Item::Action(SHOW_DESKTOP as u32, "Add all windows".into(), false)
        } else {
            Item::Disabled("Add all windows".into())
        },
        Item::Action(DIAGNOSTICS as u32, "Diagnostics…".into(), false),
        Item::Separator,
        Item::Action(
            RESTORE_ALL as u32,
            "Restore all and stop    Ctrl+Alt+F12".into(),
            false,
        ),
        Item::Action(9001, "Restore all and exit".into(), false),
    ];
    let mut at = POINT::default();
    GetCursorPos(&mut at);
    if anchor_button {
        let mut r = RECT::default();
        GetWindowRect(GetDlgItem(h, DIAGNOSTICS as i32), &mut r);
        at = POINT {
            x: r.left,
            y: r.bottom,
        };
    }
    SetForegroundWindow(h);
    if let Ok(action) = crate::dialogs::popup(h, &items, at) {
        if action == 9001 {
            PostMessageW(h, WM_CLOSE, 0, 0);
        } else if action != 0 {
            PostMessageW(h, WM_COMMAND, action as usize, 0);
        }
    }
    PostMessageW(h, WM_NULL, 0, 0);
}
