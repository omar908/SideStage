//! In-memory return target for the explicit managed-desktop toggle.
#[derive(Clone, Debug)]
pub struct Bookmark {
    pub group: Option<u64>,
    pub windows: Vec<(u64, u64)>,
    pub focus: Option<u64>,
    pub label: String,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Return {
    Group(u64),
    Windows {
        targets: Vec<u64>,
        focus: Option<u64>,
    },
}
impl Bookmark {
    pub fn resolve(&self, groups: &[u64], current: &[(u64, u64)]) -> Result<Return, String> {
        if let Some(id) = self.group {
            return if groups.contains(&id) {
                Ok(Return::Group(id))
            } else {
                Err("The previous group was deleted. Open another group to continue.".into())
            };
        }
        let targets = self
            .windows
            .iter()
            .filter(|source| current.contains(source))
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        if targets.is_empty() {
            return Err("The previous workspace's windows are no longer available. Open another group to continue.".into());
        }
        let focus = self
            .focus
            .filter(|id| targets.contains(id))
            .or_else(|| targets.first().copied());
        Ok(Return::Windows { targets, focus })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bookmark() -> Bookmark {
        Bookmark {
            group: None,
            windows: vec![(1, 10), (2, 20)],
            focus: Some(2),
            label: "Previous workspace".into(),
        }
    }
    #[test]
    fn saved_group_returns_by_identity_even_when_all_members_are_closed() {
        let mut b = bookmark();
        b.group = Some(7);
        assert_eq!(b.resolve(&[7], &[]).unwrap(), Return::Group(7));
        assert!(b.resolve(&[8], &[(1, 10), (2, 20)]).is_err());
    }
    #[test]
    fn app_workspace_returns_only_recorded_window_lifetimes_not_reused_handles_or_new_sources() {
        let b = bookmark();
        assert_eq!(
            b.resolve(&[], &[(1, 11), (2, 20), (3, 30)]).unwrap(),
            Return::Windows {
                targets: vec![2],
                focus: Some(2)
            }
        );
        assert_eq!(b.windows, vec![(1, 10), (2, 20)]);
    }
    #[test]
    fn closed_focus_falls_back_to_a_survivor_and_fully_closed_workspace_cannot_restore() {
        let b = bookmark();
        assert_eq!(
            b.resolve(&[], &[(1, 10)]).unwrap(),
            Return::Windows {
                targets: vec![1],
                focus: Some(1)
            }
        );
        assert!(b.resolve(&[], &[]).is_err());
        assert!(b.resolve(&[], &[(1, 99), (2, 99)]).is_err());
    }
    #[test]
    fn exact_multi_app_workspace_keeps_original_order_and_cannot_focus_an_unrelated_source() {
        let mut b = bookmark();
        b.focus = Some(999);
        assert_eq!(
            b.resolve(&[], &[(2, 20), (1, 10), (999, 1)]).unwrap(),
            Return::Windows {
                targets: vec![1, 2],
                focus: Some(1)
            }
        );
    }
}
