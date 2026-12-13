//! Native lifecycle adapter: policy/source ownership is in tracking, never rendering or window actions.
use super::*;
use crate::tracking::{Display, Event, Topology};
pub(super) const MESSAGE: u32 = WM_APP + 26;
pub(super) const TIMER: usize = 7;
const SUSPEND: usize = 1;
const RESUME: usize = 2;
const DISPLAY: usize = 3;
const REFRESH: usize = 4;
const INTERACTIVE_RESUME: usize = 5;
impl App {
    pub(super) fn display_signature(monitors: &[Monitor]) -> Vec<Display> {
        monitors
            .iter()
            .map(|m| Display {
                device: m.label.clone(),
                bounds: [m.bounds.left, m.bounds.top, m.bounds.right, m.bounds.bottom],
            })
            .collect()
    }
    pub(super) unsafe fn handle_window_event(&mut self, event: Event) {
        let at = match event {
            Event::MinimizeStarted { at, .. } | Event::ForegroundChanged { at, .. } => at,
        };
        // Use this native event's timestamp so the first selection leaving a game is retained.
        self.refresh_fullscreen_pause_at(at);
        if !self.fullscreen_pause.accepts(at) {
            return;
        }
        match event {
            Event::MinimizeStarted { window, at } => self.queue_minimize(window, at),
            Event::ForegroundChanged { window, at } => self.queue_foreground(window, at),
        }
    }
    pub(super) unsafe fn start_enrollment(&mut self) -> Result<(), String> {
        if !self.hotkey {
            return Err("Emergency hotkey unavailable; automatic enrollment stays paused".into());
        }
        if self.tracking.blocked() || !self.session.healthy() {
            self.block_tracking();
            return Err("Recovery guard unavailable; restart before enabling tracking".into());
        }
        let created = self.dock.is_none();
        if created {
            self.dock = Some(crate::dock::Dock::new(self.window)?);
        }
        if let Err(error) = self.place_dock() {
            if created {
                self.dock.take();
            }
            return Err(error);
        }
        let window = self.window;
        if let Err(error) = self.tracking.enable(
            windows_sys::Win32::System::SystemInformation::GetTickCount(),
            true,
            || crate::window_events::Source::new(window),
        ) {
            if created {
                self.dock.take();
            }
            return Err(error);
        }
        self.resume_parking_work();
        self.desktop_gate.reset();
        SetWindowTextW(self.control(AUTO), wide("Pause").as_ptr());
        Ok(())
    }
    pub(super) unsafe fn pause_enrollment(&mut self) {
        self.tracking.pause();
        self.clear_tracking_events();
        if self.parking_checks.is_empty() && !self.previews.iter().any(|p| p.parking.is_some()) {
            KillTimer(self.window, 3);
        }
        SetWindowTextW(self.control(AUTO), wide("Resume").as_ptr());
    }
    pub(super) fn clear_tracking_events(&mut self) {
        unsafe {
            self.cancel_startup_collection();
        }
        unsafe {
            self.cancel_foreground_retry();
        }
        self.pending_minimize.clear();
        self.minimize_groups.clear();
    }
    pub(super) unsafe fn block_tracking(&mut self) {
        let first = !self.tracking.blocked();
        self.tracking.block();
        self.session.cancel_activation_checks();
        self.ignore_minimize.clear();
        self.wake_refresh.cancel();
        KillTimer(self.window, TIMER);
        KillTimer(self.window, 3);
        self.clear_tracking_events();
        self.parking_checks.clear();
        for p in &mut self.previews {
            p.parking = None;
        }
        SetWindowTextW(self.control(AUTO), wide("Resume").as_ptr());
        if first {
            self.notice =
                "Recovery guard stopped/intervened. Restart before more experiments.".into();
        }
    }
    unsafe fn freeze_tracking(&mut self) {
        self.session.pulse();
        if !self.tracking.suspended() {
            self.tracking.suspend();
            self.session.cancel_activation_checks();
            self.ignore_minimize.clear();
            self.clear_tracking_events();
            for pending in self
                .previews
                .iter_mut()
                .filter_map(|p| p.parking.as_mut())
                .chain(self.parking_checks.values_mut())
            {
                pending.deadline.pause();
            }
        }
        KillTimer(self.window, 3);
        self.cancel_peek();
        self.cancel_group_drag();
        if let Some(w) = &self.overview {
            w.hide();
        }
    }
    pub(super) unsafe fn resume_parking_work(&mut self) {
        if self.fullscreen_pause.paused {
            return;
        }
        for pending in self
            .previews
            .iter_mut()
            .filter_map(|p| p.parking.as_mut())
            .chain(self.parking_checks.values_mut())
        {
            pending.deadline.resume();
        }
        if !self.parking_checks.is_empty() || self.previews.iter().any(|p| p.parking.is_some()) {
            SetTimer(self.window, 3, 100, None);
        }
    }
    unsafe fn schedule_tracking_refresh(&mut self) {
        if self.wake_refresh.request() {
            PostMessageW(self.window, MESSAGE, REFRESH, 0);
        }
    }
    unsafe fn refresh_tracking_platform(&mut self) -> Result<(), String> {
        let monitors = platform::monitors();
        let signature = Self::display_signature(&monitors);
        match crate::tracking::topology(&self.tracking_displays, &signature) {
            Topology::Unavailable => return Err("Waiting for displays to become available".into()),
            Topology::Changed => {
                // Keep the established recovery safeguard for actual physical-layout changes.
                self.wake_refresh.cancel();
                KillTimer(self.window, TIMER);
                self.resume_parking_work();
                let restored = self.restore_all_and_stop();
                // A failed stop retains source/journal records, but must not trigger dock-driven reflow.
                if restored.is_err() {
                    self.dock.take();
                }
                self.tracking_displays = signature;
                self.set_monitors(monitors);
                self.move_to_monitor();
                self.notice=match restored {
                    Ok(())=>"Display layout changed; windows restored and enrollment stopped. Use Resume to continue.".into(),
                    Err(error)=>format!("Display layout changed; enrollment stopped. Some windows still need recovery: {error}"),
                };
                let healthy = self.session.healthy();
                self.tracking.rebind(
                    windows_sys::Win32::System::SystemInformation::GetTickCount(),
                    healthy,
                    || Err("Enrollment remains paused after display changes".into()),
                )?;
                return Ok(());
            }
            Topology::Same => {}
        }
        self.set_monitors(monitors);
        self.update_font();
        if self.dock.is_some() {
            self.repair_dock()?;
        }
        // Recreate passive capture resources after DWM/GPU power transitions; never show/park sources here.
        for p in &mut self.previews {
            if !self.fullscreen_pause.paused
                && p.identity.as_ref().is_some_and(platform::same_window)
            {
                p.thumbnail = Renderer::create(self.window, platform::hwnd(p.source.handle))?;
                self.session.pulse();
            }
        }
        self.custom_renderers.clear();
        let window = self.window;
        let healthy = self.session.healthy();
        self.tracking.rebind(
            windows_sys::Win32::System::SystemInformation::GetTickCount(),
            healthy,
            || crate::window_events::Source::new(window),
        )?;
        self.tracking_displays = signature;
        self.resume_parking_work();
        self.notice = if self.tracking.enabled() {
            "Window tracking and previews refreshed after resume"
        } else {
            "Display resources refreshed; enrollment remains paused"
        }
        .into();
        SetWindowTextW(
            self.control(AUTO),
            wide(if self.tracking.requested() {
                "Pause"
            } else {
                "Resume"
            })
            .as_ptr(),
        );
        self.layout();
        Ok(())
    }
    unsafe fn try_tracking_refresh(&mut self) {
        if !self.wake_refresh.begin() {
            KillTimer(self.window, TIMER);
            return;
        }
        self.session.pulse();
        if self.tracking.blocked() || !self.session.healthy() {
            self.block_tracking();
            return;
        }
        match self.refresh_tracking_platform() {
            Ok(()) => {
                self.wake_refresh.complete();
                KillTimer(self.window, TIMER);
            }
            Err(error) => {
                if !self.session.healthy() {
                    self.block_tracking();
                    return;
                }
                self.notice = format!("Resume refresh: {error}");
                if self.wake_refresh.retry() {
                    SetTimer(self.window, TIMER, 500, None);
                } else {
                    self.wake_refresh.cancel();
                    KillTimer(self.window, TIMER);
                    self.resume_parking_work();
                    self.notice
                        .push_str(". Automatic retry stopped; use Resume to retry tracking.");
                    SetWindowTextW(self.control(AUTO), wide("Resume").as_ptr());
                }
                self.sync_diagnostics();
            }
        }
    }
    unsafe fn tracking_display_changed(&mut self) {
        if self.tracking.suspended() {
            return;
        }
        let monitors = platform::monitors();
        match crate::tracking::topology(
            &self.tracking_displays,
            &Self::display_signature(&monitors),
        ) {
            Topology::Same => {
                self.set_monitors(monitors);
                if self.dock.is_some() {
                    if let Err(e) = self.place_dock() {
                        self.notice = e;
                    }
                }
                self.layout();
            }
            _ => {
                self.freeze_tracking();
                self.schedule_tracking_refresh();
            }
        }
    }
}
fn power_action(event: u32) -> Option<usize> {
    match event {
        PBT_APMSUSPEND => Some(SUSPEND),
        PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMECRITICAL => Some(RESUME),
        PBT_APMRESUMESUSPEND => Some(INTERACTIVE_RESUME),
        _ => None,
    }
}
pub(super) unsafe fn handle(
    ptr: *const RefCell<App>,
    h: HWND,
    msg: u32,
    w: WPARAM,
    _l: LPARAM,
) -> Option<LRESULT> {
    let action = match msg {
        WM_POWERBROADCAST => power_action(w as u32)?,
        WM_DISPLAYCHANGE => DISPLAY,
        MESSAGE => w,
        WM_TIMER if w == TIMER => REFRESH,
        _ => return None,
    };
    let Ok(mut app) = (*ptr).try_borrow_mut() else {
        PostMessageW(h, MESSAGE, action, 0);
        return Some(if msg == WM_POWERBROADCAST { 1 } else { 0 });
    };
    match action {
        SUSPEND => {
            app.wake_refresh.suspend();
            KillTimer(h, TIMER);
            app.freeze_tracking();
        }
        RESUME => {
            app.freeze_tracking();
            app.schedule_tracking_refresh();
        }
        INTERACTIVE_RESUME => {
            if app
                .wake_refresh
                .needs_interactive_resume(app.tracking.suspended())
            {
                app.freeze_tracking();
                app.schedule_tracking_refresh();
            }
        }
        DISPLAY => app.tracking_display_changed(),
        REFRESH => app.try_tracking_refresh(),
        _ => {}
    }
    Some(if msg == WM_POWERBROADCAST { 1 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_resume_variants_refresh_but_unrelated_power_notifications_do_not() {
        assert_eq!(power_action(PBT_APMSUSPEND), Some(SUSPEND));
        for event in [PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMECRITICAL] {
            assert_eq!(power_action(event), Some(RESUME));
        }
        assert_eq!(power_action(PBT_APMRESUMESUSPEND), Some(INTERACTIVE_RESUME));
        assert_eq!(power_action(PBT_APMPOWERSTATUSCHANGE), None);
        assert_eq!(power_action(PBT_POWERSETTINGCHANGE), None);
    }
    #[test]
    fn work_area_changes_do_not_trigger_physical_display_recovery() {
        let first = Monitor {
            label: "DISPLAY1".into(),
            bounds: RECT {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 1600,
            },
            area: RECT {
                left: 260,
                top: 0,
                right: 2560,
                bottom: 1550,
            },
        };
        let mut second = first.clone();
        second.area.left = 0;
        assert_eq!(
            crate::tracking::topology(
                &App::display_signature(&[first]),
                &App::display_signature(&[second])
            ),
            Topology::Same
        );
    }
}
