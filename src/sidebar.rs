//! Transactional stage switching, independent of Win32 and rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Park,
    Show,
    Focus,
}
pub fn transition(
    shown: &mut Vec<u64>,
    active: &mut Option<u64>,
    targets: &[u64],
    focus: Option<u64>,
    mut perform: impl FnMut(Action, u64) -> Result<(), String>,
) -> Result<(), String> {
    if focus.is_some_and(|h| !targets.contains(&h)) {
        return Err("Focus target is outside the stage".into());
    }
    let previous = shown.clone();
    let previous_focus = *active;
    let result = (|| {
        for h in previous.iter().filter(|h| !targets.contains(h)).copied() {
            perform(Action::Park, h)?;
            shown.retain(|w| *w != h);
        }
        for h in targets {
            if !shown.contains(h) {
                perform(Action::Show, *h)?;
                shown.push(*h);
            }
        }
        if let Some(h) = focus {
            perform(Action::Focus, h)?;
            *active = Some(h);
        } else if active.is_some_and(|h| !shown.contains(&h)) {
            *active = None;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut errors = vec![error];
        for h in shown.clone().into_iter().filter(|h| !previous.contains(h)) {
            match perform(Action::Park, h) {
                Ok(()) => shown.retain(|w| *w != h),
                Err(e) => errors.push(format!("Rollback park: {e}")),
            }
        }
        for h in &previous {
            if !shown.contains(h) {
                match perform(Action::Show, *h) {
                    Ok(()) => shown.push(*h),
                    Err(e) => errors.push(format!("Rollback restore: {e}")),
                }
            }
        }
        *active = None;
        if let Some(h) = previous_focus.filter(|h| shown.contains(h)) {
            match perform(Action::Focus, h) {
                Ok(()) => *active = Some(h),
                Err(e) => errors.push(format!("Rollback focus: {e}")),
            }
        }
        return Err(errors.join("; "));
    }
    Ok(())
}
/// Open one member alongside the current workspace, without parking other sources.
pub fn open_individual(
    shown: &mut Vec<u64>,
    active: &mut Option<u64>,
    target: u64,
    mut perform: impl FnMut(Action, u64) -> Result<(), String>,
) -> Result<(), String> {
    if !shown.contains(&target) {
        perform(Action::Show, target)?;
        shown.push(target);
    }
    perform(Action::Focus, target)?;
    *active = Some(target);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_stage_parks_only_shown_sources_without_opening_or_focusing_anything() {
        let mut shown = vec![11, 22];
        let mut active = Some(22);
        let mut calls = vec![];
        transition(&mut shown, &mut active, &[], None, |action, id| {
            calls.push((action, id));
            Ok(())
        })
        .unwrap();
        assert!(shown.is_empty());
        assert_eq!(active, None);
        assert_eq!(calls, vec![(Action::Park, 11), (Action::Park, 22)]);
        transition(&mut shown, &mut active, &[], None, |_, _| {
            panic!("Already showing the desktop")
        })
        .unwrap();
    }
    #[test]
    fn desktop_parking_failure_restores_the_previous_shown_workspace() {
        let mut shown = vec![11, 22];
        let mut active = Some(22);
        let mut calls = vec![];
        assert!(
            transition(&mut shown, &mut active, &[], None, |action, id| {
                calls.push((action, id));
                if action == Action::Park && id == 22 {
                    Err("Refused parking".into())
                } else {
                    Ok(())
                }
            })
            .is_err()
        );
        shown.sort_unstable();
        assert_eq!(shown, vec![11, 22]);
        assert_eq!(active, Some(22));
        assert_eq!(
            calls,
            vec![
                (Action::Park, 11),
                (Action::Park, 22),
                (Action::Show, 11),
                (Action::Focus, 22)
            ]
        );
    }
    #[test]
    fn group_switch_parks_previous_members_and_focuses_only_once() {
        let mut shown = vec![1, 2];
        let mut active = Some(2);
        let mut calls = vec![];
        transition(&mut shown, &mut active, &[3, 4], Some(4), |a, h| {
            calls.push((a, h));
            Ok(())
        })
        .unwrap();
        assert_eq!(shown, vec![3, 4]);
        assert_eq!(active, Some(4));
        assert_eq!(
            calls,
            vec![
                (Action::Park, 1),
                (Action::Park, 2),
                (Action::Show, 3),
                (Action::Show, 4),
                (Action::Focus, 4)
            ]
        );
    }
    #[test]
    fn park_group_leaves_other_shown_windows_alone_and_does_not_focus() {
        let mut shown = vec![1, 2, 3];
        let mut active = Some(1);
        let mut calls = vec![];
        transition(&mut shown, &mut active, &[3], None, |a, h| {
            calls.push((a, h));
            Ok(())
        })
        .unwrap();
        assert_eq!(shown, vec![3]);
        assert_eq!(calls, vec![(Action::Park, 1), (Action::Park, 2)]);
        assert_eq!(active, None);
    }
    #[test]
    fn failed_member_restoration_rolls_back_the_previous_stage() {
        let mut shown = vec![1, 2];
        let mut active = Some(2);
        let mut calls = vec![];
        assert!(
            transition(&mut shown, &mut active, &[3, 4], Some(4), |a, h| {
                calls.push((a, h));
                if a == Action::Show && h == 4 {
                    Err("failed".into())
                } else {
                    Ok(())
                }
            })
            .is_err()
        );
        assert_eq!(shown, vec![1, 2]);
        assert_eq!(active, Some(2));
        assert!(calls.contains(&(Action::Park, 3)));
    }
    #[test]
    fn rollback_failure_keeps_remaining_windows_tracked() {
        let mut shown = vec![1];
        let mut active = Some(1);
        assert!(transition(&mut shown, &mut active, &[2], Some(2), |a, h| {
            if (a == Action::Focus && h == 2) || (a == Action::Show && h == 1) {
                Err("failed".into())
            } else {
                Ok(())
            }
        })
        .is_err());
        assert!(shown.is_empty());
        assert_eq!(active, None);
    }
    #[test]
    fn already_shown_group_only_changes_focus() {
        let mut shown = vec![1, 2];
        let mut active = Some(1);
        let mut calls = Vec::new();
        transition(&mut shown, &mut active, &[1, 2], Some(2), |a, h| {
            calls.push((a, h));
            Ok(())
        })
        .unwrap();
        assert_eq!(calls, vec![(Action::Focus, 2)]);
        assert_eq!(shown, vec![1, 2]);
    }
    #[test]
    fn parking_failure_never_shows_target_members() {
        let mut shown = vec![1];
        let mut active = Some(1);
        let mut calls = Vec::new();
        assert!(
            transition(&mut shown, &mut active, &[2, 3], Some(2), |a, h| {
                calls.push((a, h));
                if a == Action::Park {
                    Err("failed".into())
                } else {
                    Ok(())
                }
            })
            .is_err()
        );
        assert_eq!(shown, vec![1]);
        assert!(!calls.iter().any(|(_, h)| *h == 2 || *h == 3));
    }
    #[test]
    fn invalid_focus_cannot_move_any_window() {
        let mut shown = vec![1];
        let mut active = Some(1);
        assert!(
            transition(&mut shown, &mut active, &[2], Some(3), |_, _| panic!(
                "must not mutate"
            ))
            .is_err()
        );
        assert_eq!(shown, vec![1]);
    }
}

#[cfg(test)]
mod individual_tests {
    use super::*;
    #[test]
    fn opening_one_member_leaves_other_shown_windows_and_parked_siblings_alone() {
        let mut shown = vec![1, 2];
        let mut active = Some(2);
        let mut calls = Vec::new();
        open_individual(&mut shown, &mut active, 3, |a, h| {
            calls.push((a, h));
            Ok(())
        })
        .unwrap();
        assert_eq!(shown, vec![1, 2, 3]);
        assert_eq!(active, Some(3));
        assert_eq!(calls, vec![(Action::Show, 3), (Action::Focus, 3)]);
        calls.clear();
        open_individual(&mut shown, &mut active, 3, |a, h| {
            calls.push((a, h));
            Ok(())
        })
        .unwrap();
        assert_eq!(calls, vec![(Action::Focus, 3)]);
    }
    #[test]
    fn failed_focus_keeps_a_restored_member_tracked_without_parking_the_workspace() {
        let mut shown = vec![1];
        let mut active = Some(1);
        assert!(
            open_individual(&mut shown, &mut active, 2, |a, _| if a == Action::Focus {
                Err("denied".into())
            } else {
                Ok(())
            })
            .is_err()
        );
        assert_eq!(shown, vec![1, 2]);
        assert_eq!(active, Some(1));
    }
}
