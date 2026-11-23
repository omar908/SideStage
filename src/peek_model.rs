//! Passive hover timing; actions never activate or move source windows.
pub type Key = (u64, u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Show(Key),
    Hide,
}
#[derive(Default)]
pub struct Policy {
    candidate: Option<Key>,
    since: u64,
    shown: Option<Key>,
    outside: Option<u64>,
    dismissed: Option<Key>,
}
pub const HOVER_MS: u64 = 500;
pub const GRACE_MS: u64 = 220;
impl Policy {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn shown(&self) -> Option<Key> {
        self.shown
    }
    pub fn running(&self) -> bool {
        self.candidate.is_some() || self.shown.is_some()
    }
    pub fn update(
        &mut self,
        now: u64,
        target: Option<Key>,
        inside: bool,
        blocked: bool,
        escape: bool,
    ) -> Option<Decision> {
        if blocked || escape {
            let hide = self.shown.take().is_some();
            self.candidate = None;
            self.outside = None;
            if escape {
                self.dismissed = target;
            }
            return hide.then_some(Decision::Hide);
        }
        if target != self.dismissed {
            self.dismissed = None;
        }
        if target.is_some() && target == self.dismissed {
            return None;
        }
        if let Some(key) = target {
            self.outside = None;
            if self.shown == Some(key) {
                return None;
            }
            if self.candidate != Some(key) {
                self.candidate = Some(key);
                self.since = now;
                if self.shown.take().is_some() {
                    return Some(Decision::Hide);
                }
            }
            if now.saturating_sub(self.since) >= HOVER_MS {
                self.shown = Some(key);
                self.candidate = None;
                return Some(Decision::Show(key));
            }
        } else if self.shown.is_some() {
            if inside {
                self.outside = None;
            } else {
                let since = *self.outside.get_or_insert(now);
                if now.saturating_sub(since) >= GRACE_MS {
                    self.shown = None;
                    self.outside = None;
                    return Some(Decision::Hide);
                }
            }
        } else {
            self.candidate = None;
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dwell_then_grace_keeps_preview_open_under_pointer() {
        let mut p = Policy::default();
        assert_eq!(p.update(0, Some((1, 10)), false, false, false), None);
        assert_eq!(p.update(499, Some((1, 10)), false, false, false), None);
        assert_eq!(
            p.update(500, Some((1, 10)), false, false, false),
            Some(Decision::Show((1, 10)))
        );
        assert_eq!(p.update(600, None, true, false, false), None);
        p.update(700, None, false, false, false);
        assert_eq!(p.update(919, None, false, false, false), None);
        assert_eq!(
            p.update(920, None, false, false, false),
            Some(Decision::Hide)
        );
    }
    #[test]
    fn switching_identity_restarts_dwell_and_escape_requires_leaving_target() {
        let mut p = Policy::default();
        p.update(0, Some((1, 10)), false, false, false);
        p.update(300, Some((1, 11)), false, false, false);
        assert_eq!(p.update(500, Some((1, 11)), false, false, false), None);
        assert_eq!(
            p.update(800, Some((1, 11)), false, false, false),
            Some(Decision::Show((1, 11)))
        );
        assert_eq!(
            p.update(900, Some((1, 11)), false, false, true),
            Some(Decision::Hide)
        );
        assert_eq!(p.update(2000, Some((1, 11)), false, false, false), None);
        p.update(2100, None, false, false, false);
        p.update(2200, Some((1, 11)), false, false, false);
        assert_eq!(
            p.update(2700, Some((1, 11)), false, false, false),
            Some(Decision::Show((1, 11)))
        );
    }
    #[test]
    fn blocked_or_departed_hover_cannot_open_a_preview() {
        let mut p = Policy::default();
        p.update(0, Some((1, 10)), false, false, false);
        p.update(200, None, false, false, false);
        assert!(!p.running());
        p.update(300, Some((1, 10)), false, false, false);
        p.update(900, Some((1, 10)), false, true, false);
        assert!(!p.running());
    }
}
