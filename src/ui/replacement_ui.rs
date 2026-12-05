//! Explicit placeholder replacement; window lifetimes are checked again after the modal picker.
use super::*;
use crate::custom_groups::Entry;
struct Choice {
    item: crate::replacement_picker::Item,
    entry: Entry,
    token: u64,
    ticket: custom_ui::SelectionTicket,
}
pub(super) unsafe fn replace(
    ptr: *const RefCell<App>,
    owner: HWND,
    id: u64,
    handle: u64,
) -> Result<(), String> {
    let result = replace_inner(ptr, owner, id, handle);
    if let Err(error) = &result {
        MessageBoxW(
            owner,
            wide(error).as_ptr(),
            wide("Replace closed window").as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
    result
}
unsafe fn replace_inner(
    ptr: *const RefCell<App>,
    owner: HWND,
    id: u64,
    handle: u64,
) -> Result<(), String> {
    let (name, old, choices) = {
        let app = (*ptr).borrow();
        let group = app.custom_groups.group(id)?;
        let old = group
            .entries
            .iter()
            .find(|e| e.layout.hwnd == handle)
            .ok_or("Placeholder no longer exists")?
            .clone();
        if app.excluded_apps.contains(&old.app_key) {
            return Err("Allow this app again in Settings before replacing its saved slot.".into());
        }
        if custom_ui::marker_matches(&old) {
            return Err("This window is still open; use Edit members instead".into());
        }
        let mut choices = Vec::new();
        for p in app
            .previews
            .iter()
            .filter(|p| p.parking.is_none() && !app.user_excluded(p.source.handle))
        {
            if group
                .entries
                .iter()
                .any(|e| e != &old && e.layout.hwnd == p.source.handle)
            {
                continue;
            }
            let Some(ticket) = custom_ui::SelectionTicket::new(p.source.handle) else {
                continue;
            };
            if let Ok(entry) = app.custom_entry(p.source.handle) {
                choices.push(Choice {
                    item: crate::replacement_picker::Item::new(
                        format!("{} — {}", p.chrome.app_name, p.source.title),
                        p.chrome.icon_handle(),
                    ),
                    entry,
                    token: p.chrome.token,
                    ticket,
                });
            }
        }
        choices.sort_by_key(|c| c.item.title.to_lowercase());
        (group.name.clone(), old, choices)
    };
    if choices.is_empty() {
        MessageBoxW(owner, wide("No eligible staged windows. Stage a window first, then try Replace again. Windows already in this group are excluded.").as_ptr(), wide("Replace closed window").as_ptr(), MB_OK | MB_ICONINFORMATION);
        return Ok(());
    }
    let items = choices
        .iter()
        .map(|c| crate::replacement_picker::Item::new(c.item.title.clone(), c.item.icon_handle()))
        .collect::<Vec<_>>();
    let Some(index) = crate::replacement_picker::show(owner, &name, &old.title, &items)? else {
        return Ok(());
    };
    let choice = choices.get(index).ok_or("Selection changed")?;
    let mut app = (*ptr).borrow_mut();
    if custom_ui::marker_matches(&old) {
        return Err("The old window is available again; reopen the group".into());
    }
    if !choice.ticket.valid()
        || !custom_ui::marker_matches(&choice.entry)
        || !app.previews.iter().any(|p| {
            p.source.handle == choice.entry.layout.hwnd
                && p.chrome.token == choice.token
                && p.parking.is_none()
                && p.identity
                    .as_ref()
                    .is_some_and(|w| choice.entry.matches(w) && platform::same_window(w))
        })
    {
        return Err("The selected window closed or changed. Reopen Replace closed window.".into());
    }
    let mut edited = app.custom_groups.clone();
    let replacement = edited.replace(id, &old, choice.entry.clone())?;
    if app.active_custom == Some(id) {
        app.capture_app_window(replacement.layout.hwnd)?;
        // Retain the independent app baseline captured before moving the source.
        edited.app_layouts = app.custom_groups.app_layouts.clone();
        app.apply_entry(replacement.layout.hwnd, &replacement, Some(id))?;
        if let Some(p) = app
            .previews
            .iter_mut()
            .find(|p| p.source.handle == replacement.layout.hwnd)
        {
            p.presented = true;
            p.state = "Shown".into();
        }
    }
    app.custom_groups = edited;
    app.save_preferences();
    app.notice = "Closed window replaced; saved group layout preserved".into();
    app.layout();
    Ok(())
}
