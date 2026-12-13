//! Shared native enrollment: guard/capacity, capture/chrome, journal, rollback and preview insertion.
use super::*;
impl App {
    pub(super) unsafe fn add_source(
        &mut self,
        c: Candidate,
        from_minimize: bool,
    ) -> Result<(), String> {
        self.enroll_source(
            c,
            if from_minimize {
                crate::enrollment::Intent::Minimized
            } else {
                crate::enrollment::Intent::Park
            },
        )
    }
    pub(super) unsafe fn enroll_source(
        &mut self,
        c: Candidate,
        mode: crate::enrollment::Intent,
    ) -> Result<(), String> {
        if self.fullscreen_pause.paused {
            return Err("SideStage is temporarily paused for a fullscreen app".into());
        }
        self.require_allowed(c.handle)?;
        let from_minimize = mode.minimized();
        let source_handle = c.handle;
        if let Some(index) = self
            .previews
            .iter()
            .position(|p| p.source.handle == c.handle)
        {
            mode.existing(
                self.session.managed(c.handle).is_ok(),
                self.previews[index].parking.is_some(),
            )?;
            self.previews[index].presented = true;
            self.previews[index].state = "Shown".into();
            return Ok(());
        }
        crate::enrollment::admit(
            self.previews.len(),
            crate::model::MAX_MANAGED,
            self.hotkey,
            self.session.healthy(),
        )?;
        let thumbnail = Renderer::create(self.window, platform::hwnd(c.handle))?;
        let chrome = crate::cards::Chrome::new(self.window, platform::hwnd(c.handle), self.font)?;
        if self.dock.is_none() {
            self.dock = Some(crate::dock::Dock::new(self.window)?);
            self.place_dock()?;
        }
        let observed = self
            .tracking
            .source()
            .and_then(|w| w.geometry(platform::hwnd(c.handle)));
        let mut target = None;
        let moved = if mode.visible() {
            self.session.track(platform::hwnd(c.handle))
        } else if from_minimize {
            self.session
                .begin_minimized_parking(platform::hwnd(c.handle), observed.as_ref())
        } else {
            self.session
                .park_with_layout(platform::hwnd(c.handle), None)
                .map(|value| {
                    target = Some(value);
                })
        };
        if let Err(error) = moved {
            if let Err(restore) = self.session.restore(Some(c.handle)) {
                self.previews.push(Preview {
                    custom_scope: None,
                    source: c.clone(),
                    chrome,
                    parking: None,
                    presented: false,
                    identity: self.session.managed(c.handle).ok(),
                    latest_placement: None,
                    thumbnail,
                    state: "Recovery needed".into(),
                });
                return Err(format!("{error}; {restore}"));
            }
            return Err(error);
        }
        let identity = self.session.managed(c.handle)?;
        self.previews.push(Preview {
            custom_scope: None,
            source: c,
            chrome,
            parking: from_minimize.then(PendingParking::new),
            presented: mode.visible(),
            latest_placement: Some(identity.clone()),
            identity: Some(identity),
            thumbnail,
            state: if mode.visible() {
                "Shown"
            } else if from_minimize {
                "Preparing preview"
            } else {
                "Parking"
            }
            .into(),
        });
        if let Some(target) = target {
            self.queue_parking_check(source_handle, target);
        }
        if mode.preserve_app_layout() {
            self.adopt_app_layout(source_handle);
        }
        if mode.select() {
            self.selected = self.previews.len() - 1;
        }
        if from_minimize {
            SetTimer(self.window, 3, 100, None);
        }
        if mode.select() {
            self.reveal_selected();
        }
        if let Err(error) = self.sync_app_memberships() {
            self.notice = error;
        }
        Ok(())
    }
}
