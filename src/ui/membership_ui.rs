//! One app/window editor shared by group creation and membership editing.
use super::*;
use crate::{
    custom_groups::{AppMember, Entry},
    membership_model::{AppChoice, WindowChoice},
};
struct Source {
    existing: Option<Entry>,
    candidate: Option<Candidate>,
    ticket: Option<custom_ui::SelectionTicket>,
}
pub(super) unsafe fn edit(ptr: *const RefCell<App>, owner: HWND, id: u64) -> Result<(), String> {
    run(ptr, owner, Some(id), false)
}
pub(super) unsafe fn create(
    ptr: *const RefCell<App>,
    owner: HWND,
    visible: bool,
) -> Result<(), String> {
    run(ptr, owner, None, visible)
}
pub(super) unsafe fn add(ptr: *const RefCell<App>, owner: HWND, id: u64) -> Result<(), String> {
    run(ptr, owner, Some(id), false)
}
unsafe fn run(
    ptr: *const RefCell<App>,
    owner: HWND,
    id: Option<u64>,
    visible: bool,
) -> Result<(), String> {
    let (name, original, choices, sources) = {
        let app = (*ptr).borrow();
        let original = id
            .map(|id| app.custom_groups.group(id).cloned())
            .transpose()?;
        let name = original
            .as_ref()
            .map(|g| g.name.clone())
            .unwrap_or_else(|| {
                (1..10000)
                    .map(|i| format!("Workspace {i}"))
                    .find(|n| app.custom_groups.name(n, None).is_ok())
                    .unwrap_or("Workspace".into())
            });
        let mut grouped = std::collections::BTreeMap::<String, AppChoice>::new();
        let mut sources = std::collections::HashMap::<u64, Source>::new();
        if let Some(group) = &original {
            for rule in &group.apps {
                grouped.insert(
                    crate::app_identity::key(&rule.app_key),
                    AppChoice {
                        app: rule.clone(),
                        all: true,
                        windows: Vec::new(),
                    },
                );
            }
            for entry in &group.entries {
                // Closed app-rule instances are not exact-window placeholders; the app rule persists.
                if group.covers(&entry.app_key) && !custom_ui::marker_matches(entry) {
                    continue;
                }
                let key = crate::app_identity::key(&entry.app_key);
                let choice = grouped.entry(key).or_insert_with(|| AppChoice {
                    app: AppMember {
                        name: app_name(&entry.app_key),
                        app_key: entry.app_key.clone(),
                    },
                    all: false,
                    windows: Vec::new(),
                });
                choice.windows.push(WindowChoice {
                    handle: entry.layout.hwnd,
                    title: format!(
                        "{}{}",
                        entry.title,
                        if custom_ui::marker_matches(entry) {
                            ""
                        } else {
                            " — Application closed"
                        }
                    ),
                    selected: true,
                });
                sources.insert(
                    entry.layout.hwnd,
                    Source {
                        existing: Some(entry.clone()),
                        candidate: None,
                        ticket: None,
                    },
                );
            }
        }
        let mut candidates = app
            .previews
            .iter()
            .filter(|p| p.parking.is_none() && !app.user_excluded(p.source.handle))
            .map(|p| p.source.clone())
            .collect::<Vec<_>>();
        for c in platform::windows() {
            if !app.user_excluded(c.handle)
                && !candidates.iter().any(|w| w.handle == c.handle)
                && !app
                    .previews
                    .iter()
                    .any(|p| p.source.handle == c.handle && p.parking.is_some())
            {
                candidates.push(c);
            }
        }
        for c in candidates {
            if sources.contains_key(&c.handle) {
                continue;
            }
            let h = platform::hwnd(c.handle);
            let existing = app.previews.iter().find(|p| p.source.handle == c.handle);
            let image = platform::process_image(platform::pid(h));
            let Some(path) = existing
                .map(|p| p.chrome.app_key.clone())
                .or_else(|| platform::process_app_key(platform::pid(h)))
            else {
                continue;
            };
            let key = crate::app_identity::key(&path);
            let staged = existing.is_some();
            let selected = id.is_none()
                && if visible {
                    IsIconic(h) == 0
                        && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
                            == MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST)
                } else {
                    staged
                };
            let Some(ticket) = custom_ui::SelectionTicket::new(c.handle) else {
                continue;
            };
            let choice = grouped.entry(key).or_insert_with(|| AppChoice {
                app: AppMember {
                    name: existing
                        .map(|p| p.chrome.app_name.clone())
                        .unwrap_or_else(|| app_name(image.as_deref().unwrap_or(&path))),
                    app_key: path,
                },
                all: false,
                windows: Vec::new(),
            });
            choice.windows.push(WindowChoice {
                handle: c.handle,
                title: c.title.clone(),
                selected,
            });
            sources.insert(
                c.handle,
                Source {
                    existing: None,
                    candidate: Some(c),
                    ticket: Some(ticket),
                },
            );
        }
        let mut choices = grouped.into_values().collect::<Vec<_>>();
        choices.sort_by_key(|c| c.app.name.to_lowercase());
        (name, original, choices, sources)
    };
    let name_validation = (*ptr).borrow().custom_groups.clone();
    let Some(answer) =
        crate::membership_editor::run(owner, &name, choices, id.is_some(), (&name_validation, id))?
    else {
        return Ok(());
    };
    let mut app = (*ptr).borrow_mut();
    if let (Some(id), Some(original)) = (id, &original) {
        let current = app.custom_groups.group(id)?;
        if current.name != original.name
            || current.apps != original.apps
            || current
                .entries
                .iter()
                .filter(|e| !current.covers(&e.app_key))
                .map(|e| (e.layout.hwnd, &e.marker))
                .collect::<Vec<_>>()
                != original
                    .entries
                    .iter()
                    .filter(|e| !original.covers(&e.app_key))
                    .map(|e| (e.layout.hwnd, &e.marker))
                    .collect::<Vec<_>>()
        {
            return Err("Group membership changed while editing. Reopen Edit members.".into());
        }
    }
    app.custom_groups.name(&answer.name, id)?;
    for handle in &answer.windows {
        let source = sources.get(handle).ok_or("Selection changed")?;
        if source.candidate.is_some()
            && (!source.ticket.as_ref().is_some_and(|t| t.valid())
                || app.allowed_candidate(platform::hwnd(*handle)).is_none())
        {
            return Err("A selected window closed or changed identity. Reopen the editor.".into());
        }
    }
    let mut entries = Vec::new();
    for handle in &answer.windows {
        let source = &sources[handle];
        if let Some(existing) = &source.existing {
            let current = id
                .and_then(|id| app.custom_groups.group(id).ok())
                .and_then(|g| {
                    g.entries
                        .iter()
                        .find(|e| e.layout.hwnd == *handle && e.marker == existing.marker)
                })
                .unwrap_or(existing);
            entries.push(current.clone());
        } else if let Some(candidate) = &source.candidate {
            if !app.previews.iter().any(|p| p.source.handle == *handle) {
                app.track_visible(candidate.clone())?;
            }
            entries.push(app.custom_entry(*handle)?);
        }
    }
    // Switching to All windows preserves known per-window layouts without binding to them.
    if let Some(original) = &original {
        let current = app.custom_groups.group(original.id)?;
        for e in &current.entries {
            if answer
                .apps
                .iter()
                .any(|rule| crate::app_identity::same(&rule.app_key, &e.app_key))
                && custom_ui::marker_matches(e)
                && !entries.iter().any(|w| w.layout.hwnd == e.layout.hwnd)
            {
                entries.push(e.clone());
            }
        }
    }
    let group = if let Some(id) = id {
        app.custom_groups
            .edit_mixed(id, &answer.name, entries, answer.apps)?;
        id
    } else {
        app.custom_groups
            .create_mixed(&answer.name, entries, answer.apps)?
    };
    app.sync_app_memberships()?;
    app.refresh_windows();
    app.adopt_active_members(group)?;
    app.save_preferences();
    app.layout();
    Ok(())
}
fn app_name(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .strip_suffix(".exe")
        .unwrap_or_else(|| path.rsplit(['\\', '/']).next().unwrap_or(path))
        .into()
}
