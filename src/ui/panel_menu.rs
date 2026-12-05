//! Frequent actions stay on the sidebar; preferences live in the native Settings window.
use super::*;
pub(super) struct Snapshot {
    paused: bool,
    can_view_desktop: bool,
    desktop_label: String,
    auto_hide: bool,
    update_available: bool,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            paused: true,
            can_view_desktop: false,
            desktop_label: "Show desktop".into(),
            auto_hide: false,
            update_available: false,
        }
    }
}
impl App {
    pub(super) fn menu_snapshot(&self) -> Snapshot {
        let (can_view_desktop, desktop_label) = self.desktop_action();
        Snapshot {
            paused: !self.tracking.control_pauses(self.wake_refresh.pending()),
            can_view_desktop,
            desktop_label,
            auto_hide: self.auto_hide.enabled,
            update_available: self.updates.offer.is_some(),
        }
    }
}
pub(super) unsafe fn show(h: HWND, anchor_button: bool, snapshot: Snapshot) {
    use crate::dialogs::Item;
    let items = vec![
        if snapshot.can_view_desktop {
            Item::Action(VIEW_DESKTOP as u32, snapshot.desktop_label, false)
        } else {
            Item::Disabled(snapshot.desktop_label)
        },
        Item::Action(
            AUTO as u32,
            if snapshot.paused {
                "Resume enrollment"
            } else {
                "Pause enrollment"
            }
            .into(),
            false,
        ),
        Item::Action(
            SIDEBAR_AUTO_HIDE as u32,
            "Auto-hide".into(),
            snapshot.auto_hide,
        ),
        Item::Action(NEW_GROUP as u32, "New group…".into(), false),
        Item::Action(CUSTOM_GROUPS as u32, "Manage custom groups…".into(), false),
        if IsWindowEnabled(GetDlgItem(h, SHOW_DESKTOP as i32)) != 0 {
            Item::Action(SHOW_DESKTOP as u32, "Add all windows".into(), false)
        } else {
            Item::Disabled("Add all windows".into())
        },
        Item::Separator,
        Item::Action(SETTINGS as u32, "Settings…".into(), false),
        Item::Action(
            UPDATES as u32,
            if snapshot.update_available {
                "Update available…"
            } else {
                "Updates…"
            }
            .into(),
            false,
        ),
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
