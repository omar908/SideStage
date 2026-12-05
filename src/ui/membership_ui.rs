//! Atomic membership editing: retained entries keep their own layout snapshots.
use super::*;
use crate::{custom_groups::Entry, dialogs::PromptLabels};
struct Choice {
    label: String,
    existing: Option<Entry>,
    candidate: Option<Candidate>,
    ticket: Option<custom_ui::SelectionTicket>,
}
pub(super) unsafe fn edit(ptr: *const RefCell<App>, owner: HWND, id: u64) -> Result<(), String> {
    let (name, original, candidates) = {
        let app = (*ptr).borrow();
        let group = app.custom_groups.group(id)?;
        let mut candidates = app
            .previews
            .iter()
            .filter(|p| p.parking.is_none() && !app.user_excluded(p.source.handle))
            .map(|p| p.source.clone())
            .collect::<Vec<_>>();
        let monitor = MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST);
        for c in platform::windows() {
            let h = platform::hwnd(c.handle);
            let mut r = RECT::default();
            if IsIconic(h) == 0
                && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == monitor
                && GetWindowRect(h, &mut r) != 0
                && !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null()
                && !candidates.iter().any(|w| w.handle == c.handle)
            {
                candidates.push(c);
            }
        }
        candidates.retain(|c| {
            !app.user_excluded(c.handle) && !group.entries.iter().any(|e| e.layout.hwnd == c.handle)
        });
        candidates.sort_by_key(|c| c.title.to_lowercase());
        (group.name.clone(), group.entries.clone(), candidates)
    };
    let mut choices = original
        .iter()
        .map(|e| Choice {
            label: format!(
                "{}{}",
                e.title,
                if custom_ui::marker_matches(e) {
                    ""
                } else {
                    " — Unavailable"
                }
            ),
            existing: Some(e.clone()),
            candidate: None,
            ticket: None,
        })
        .collect::<Vec<_>>();
    for c in candidates {
        let ticket = custom_ui::SelectionTicket::new(c.handle);
        if ticket.is_some() {
            choices.push(Choice {
                label: format!("{} — Add", c.title),
                existing: None,
                candidate: Some(c),
                ticket,
            });
        }
    }
    let checked = (0..original.len()).collect::<Vec<_>>();
    let labels = choices.iter().map(|c| c.label.clone()).collect::<Vec<_>>();
    let Some(answer)=crate::dialogs::labelled_prompt(owner,"Edit group members",&name,Some(&labels),PromptLabels{field:"Group",hint:Some("Checked windows belong to this group. Uncheck to remove; check Add rows to include. Other groups and app tiles stay unchanged."),confirm:"Save members",readonly:true,selected:Some(&checked),allow_empty:true},None)? else{return Ok(());};
    let mut app = (*ptr).borrow_mut();
    let current = app.custom_groups.group(id)?.entries.clone();
    if original
        .iter()
        .map(|e| (e.layout.hwnd, &e.marker))
        .collect::<Vec<_>>()
        != current
            .iter()
            .map(|e| (e.layout.hwnd, &e.marker))
            .collect::<Vec<_>>()
    {
        return Err("Group membership changed while editing. Reopen Edit members.".into());
    }
    // Validate every new source before tracking any of them.
    for index in &answer.selected {
        let choice = choices.get(*index).ok_or("Selection changed")?;
        if let Some(c) = &choice.candidate {
            if !choice.ticket.as_ref().is_some_and(|t| t.valid())
                || app.allowed_candidate(platform::hwnd(c.handle)).is_none()
            {
                return Err(
                    "A selected window closed or changed identity. Reopen Edit members.".into(),
                );
            }
        }
    }
    let mut members = Vec::new();
    for index in answer.selected {
        let choice = &choices[index];
        if let Some(existing) = &choice.existing {
            members.push(
                current
                    .iter()
                    .find(|e| e.layout.hwnd == existing.layout.hwnd && e.marker == existing.marker)
                    .ok_or("Membership changed")?
                    .clone(),
            );
        } else if let Some(c) = &choice.candidate {
            if !app.previews.iter().any(|p| p.source.handle == c.handle) {
                app.track_visible(c.clone())?;
            }
            members.push(app.custom_entry(c.handle)?);
        }
    }
    app.custom_groups.set_members(id, members)?;
    app.adopt_active_members(id)?;
    app.save_preferences();
    app.layout();
    Ok(())
}
