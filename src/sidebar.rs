//! Switching policy, independent of Win32 and rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Park,
    Activate,
}

/// Do not park anything outside the explicitly tracked active window.
/// Failed activation attempts restore the previous active window when possible.
pub fn switch(
    active: &mut Option<u64>,
    target: u64,
    mut perform: impl FnMut(Action, u64) -> Result<(), String>,
) -> Result<(), String> {
    let previous = *active;
    if previous == Some(target) {
        return perform(Action::Activate, target);
    }
    if let Some(old) = previous {
        perform(Action::Park, old)?;
    }
    *active = None;
    match perform(Action::Activate, target) {
        Ok(()) => {
            *active = Some(target);
            Ok(())
        }
        Err(error) => {
            if let Some(old) = previous {
                match perform(Action::Activate, old) {
                    Ok(()) => *active = Some(old),
                    Err(rollback) => return Err(format!("{error}; previous window could not be reactivated: {rollback}. Use Restore all.")),
                }
            }
            Err(error)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switches_only_the_managed_pair() {
        let mut active = Some(1);
        let mut calls = Vec::new();
        switch(&mut active, 2, |a, h| {
            calls.push((a, h));
            Ok(())
        })
        .unwrap();
        assert_eq!(calls, vec![(Action::Park, 1), (Action::Activate, 2)]);
        assert_eq!(active, Some(2));
        calls.clear();
        switch(&mut active, 2, |a, h| {
            calls.push((a, h));
            Ok(())
        })
        .unwrap();
        assert_eq!(calls, vec![(Action::Activate, 2)]);
    }
    #[test]
    fn park_failure_does_not_touch_target() {
        let mut active = Some(1);
        let mut calls = Vec::new();
        assert!(switch(&mut active, 2, |a, h| {
            calls.push((a, h));
            Err("park failed".into())
        })
        .is_err());
        assert_eq!(calls, vec![(Action::Park, 1)]);
        assert_eq!(active, Some(1));
    }
    #[test]
    fn activation_failure_rolls_back_or_leaves_recovery_available() {
        for rollback_fails in [false, true] {
            let mut active = Some(1);
            let mut calls = Vec::new();
            assert!(switch(&mut active, 2, |a, h| {
                calls.push((a, h));
                if a == Action::Activate && (h == 2 || rollback_fails) {
                    Err("activation failed".into())
                } else {
                    Ok(())
                }
            })
            .is_err());
            assert_eq!(
                calls,
                vec![
                    (Action::Park, 1),
                    (Action::Activate, 2),
                    (Action::Activate, 1)
                ]
            );
            assert_eq!(active, if rollback_fails { None } else { Some(1) });
        }
    }
}
