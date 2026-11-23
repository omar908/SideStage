//! One-way UI gate around the Shell toggle. Never infer a reverse/restore action.
#[derive(Default)]
pub struct Gate {
    inflight: bool,
    waiting: bool,
}
impl Gate {
    pub fn eligible(&self, managed: usize, queued: usize, enrollment: bool) -> bool {
        managed == 0 && queued == 0 && enrollment && !self.inflight && !self.waiting
    }
    pub fn hint(
        &self,
        managed: usize,
        queued: usize,
        enrollment: bool,
        open: bool,
    ) -> &'static str {
        if managed > 0 {
            "Add all windows is available when the sidebar is empty."
        } else if queued > 0 || self.inflight {
            "Adding open windows. Please wait."
        } else if !enrollment {
            "Resume enrollment to add open windows."
        } else if self.waiting {
            "Waiting for windows to be added. If none appear, pause and resume to retry."
        } else if !open {
            "No eligible open windows to add."
        } else {
            "Add all open windows to the sidebar."
        }
    }
    pub fn begin(&mut self, managed: usize, queued: usize, enrollment: bool, open: bool) -> bool {
        if !open || !self.eligible(managed, queued, enrollment) {
            return false;
        }
        self.inflight = true;
        self.waiting = true;
        true
    }
    pub fn observe(&mut self, managed: usize) {
        if managed > 0 {
            self.waiting = false;
        }
    }
    pub fn complete(&mut self, succeeded: bool) {
        self.inflight = false;
        if !succeeded {
            self.waiting = false;
        }
    }
    pub fn reset(&mut self) {
        self.waiting = false;
    }
}
pub fn has_open_windows() -> bool {
    crate::platform::windows().iter().any(|c| unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(crate::platform::hwnd(c.handle)) == 0
    })
}
pub unsafe fn invoke() -> Result<(), String> {
    use windows::Win32::{
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER},
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED},
        },
        UI::Shell::{IShellDispatch4, Shell},
    };
    RoInitialize(RO_INIT_SINGLETHREADED).map_err(|e| format!("Initialize Show desktop: {e}"))?;
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                RoUninitialize();
            }
        }
    }
    let _apartment = Apartment;
    let shell: IShellDispatch4 =
        CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER)
            .map_err(|e| format!("Open Windows Shell: {e}"))?;
    shell
        .ToggleDesktop()
        .map_err(|e| format!("Show desktop: {e}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hints_explain_the_current_gate_without_enabling_an_action() {
        let mut gate = Gate::default();
        assert!(gate.hint(1, 0, true, true).contains("empty"));
        assert!(gate.hint(0, 0, false, true).contains("Resume"));
        assert!(gate.hint(0, 0, true, false).contains("No eligible"));
        assert!(gate.begin(0, 0, true, true));
        assert!(gate.hint(0, 0, true, true).contains("Please wait"));
        gate.complete(true);
        assert!(gate.hint(0, 0, true, true).contains("Waiting"));
        assert!(!gate.eligible(0, 0, true));
    }
    #[test]
    fn repeat_clicks_are_blocked_before_minimize_events_arrive() {
        let mut gate = Gate::default();
        assert!(gate.begin(0, 0, true, true));
        assert!(!gate.begin(0, 0, true, true));
        gate.complete(true);
        assert!(!gate.begin(0, 0, true, true));
        gate.observe(1);
        assert!(!gate.begin(1, 0, true, true));
        assert!(gate.begin(0, 0, true, true));
    }
    #[test]
    fn disabled_when_paused_nonempty_pending_or_no_open_windows() {
        let mut gate = Gate::default();
        for (managed, queued, enroll, open) in [
            (1, 0, true, true),
            (0, 1, true, true),
            (0, 0, false, true),
            (0, 0, true, false),
        ] {
            assert!(!gate.begin(managed, queued, enroll, open));
        }
        assert!(gate.begin(0, 0, true, true));
    }
    #[test]
    fn failure_allows_retry_but_reset_cannot_bypass_inflight_call() {
        let mut gate = Gate::default();
        assert!(gate.begin(0, 0, true, true));
        gate.reset();
        assert!(!gate.begin(0, 0, true, true));
        gate.complete(false);
        assert!(gate.begin(0, 0, true, true));
    }
}
