//! Reusable enrollment intentions; per-flow policies stay separate from common native setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Park,
    Minimized,
    Focus,
    Group,
}
pub fn admit(count: usize, capacity: usize, hotkey: bool, guard: bool) -> Result<(), String> {
    if count >= capacity {
        return Err("Sidebar capacity reached; source left alone".into());
    }
    if !hotkey || !guard {
        return Err("Recovery guard/emergency hotkey unavailable; cannot manage windows".into());
    }
    Ok(())
}
impl Intent {
    pub fn minimized(self) -> bool {
        self == Self::Minimized
    }
    pub fn visible(self) -> bool {
        matches!(self, Self::Focus | Self::Group)
    }
    pub fn preserve_app_layout(self) -> bool {
        self != Self::Focus
    }
    pub fn select(self) -> bool {
        self != Self::Group
    }
    pub fn existing(self, valid: bool, parking: bool) -> Result<(), String> {
        if self != Self::Group {
            return Err("Window is already in the sidebar".into());
        }
        if !valid {
            return Err("Managed source closed or changed identity".into());
        }
        if parking {
            return Err("Window is still being parked; try again after it finishes".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_enrollment_is_blocked_before_setup_without_recovery_or_capacity() {
        assert!(admit(0, 128, true, true).is_ok());
        assert!(admit(128, 128, true, true).is_err());
        assert!(admit(0, 128, false, true).is_err());
        assert!(admit(0, 128, true, false).is_err());
    }
    #[test]
    fn flow_policies_preserve_focus_and_group_layout_differences() {
        assert!(Intent::Focus.visible());
        assert!(Intent::Group.visible());
        assert!(!Intent::Focus.preserve_app_layout());
        assert!(Intent::Group.preserve_app_layout());
        assert!(Intent::Focus.select());
        assert!(!Intent::Group.select());
        assert!(Intent::Minimized.minimized());
        assert!(!Intent::Park.visible());
    }
    #[test]
    fn only_group_reuse_accepts_valid_settled_members() {
        assert!(Intent::Group.existing(true, false).is_ok());
        for i in [Intent::Focus, Intent::Park, Intent::Minimized] {
            assert!(i.existing(true, false).is_err());
        }
        assert!(Intent::Group.existing(false, false).is_err());
        assert!(Intent::Group.existing(true, true).is_err());
    }
}
