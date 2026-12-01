//! Shared language for distinct window effects; compact controls have full explanatory hints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    RemoveMembership,
    StopManaging,
    CloseWindow,
}
impl WindowAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::RemoveMembership => "Remove from this group (keep managed)",
            Self::StopManaging => "Stop managing (restore window)",
            Self::CloseWindow => "Close window",
        }
    }
    pub fn description(self) -> &'static str {
        match self {Self::RemoveMembership=>"Remove membership from this group only. The window stays managed under its app and in other groups.",Self::StopManaging=>"Restore the window and stop managing it. Remove its membership from all custom groups. The app stays open.",Self::CloseWindow=>"Ask the application to close this window. It may prompt you about unsaved work."}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removal_actions_have_distinct_labels_and_effects() {
        let membership = WindowAction::RemoveMembership;
        let stop = WindowAction::StopManaging;
        let close = WindowAction::CloseWindow;
        assert_ne!(membership.label(), stop.label());
        assert_ne!(stop.label(), close.label());
        assert!(membership.description().contains("other groups"));
        assert!(stop.description().contains("app stays open"));
        assert!(close.description().contains("unsaved work"));
    }
}
