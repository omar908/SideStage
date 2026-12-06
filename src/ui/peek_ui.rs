//! Peek uses existing member hit-testing and never opens an app header/flyout.
use super::*;
impl App {
    pub(super) unsafe fn cancel_peek(&mut self) {
        self.peek_policy.reset();
        KillTimer(self.window, 5);
        if let Some(peek) = &self.peek {
            peek.hide();
        }
    }
    pub(super) unsafe fn peek_hover_changed(&mut self) {
        if !self.hover_peek {
            self.cancel_peek();
            return;
        }
        if self.sidebar_hover.is_some() {
            SetTimer(self.window, 5, 50, None);
        } else {
            self.cancel_peek();
        }
    }
    unsafe fn peek_member(
        &self,
        key: crate::peek_model::Key,
    ) -> Option<crate::spatial_model::Member> {
        let p = self
            .previews
            .iter()
            .find(|p| p.source.handle == key.0 && p.chrome.token == key.1 && p.parking.is_none())?;
        if !p.identity.as_ref().is_some_and(platform::same_window) {
            return None;
        }
        Some(crate::spatial_model::Member {
            app_rule: None,
            closed: false,
            handle: key.0,
            token: key.1,
            title: p.source.title.clone(),
            frame: p
                .latest_placement
                .as_ref()
                .or(p.identity.as_ref())
                .and_then(|s| s.frame)
                .unwrap_or([0, 0, 800, 600]),
            focused: self.active == Some(key.0),
            ready: true,
        })
    }
    pub(super) unsafe fn tick_peek(&mut self) {
        let blocked = !self.hover_peek
            || self.auto_hide.hidden
            || self.resizing_sidebar
            || IsWindowVisible(self.window) == 0
            || IsIconic(self.window) != 0
            || self.sidebar_mode == crate::sidebar_layout::Mode::Icons
            || !GetPropW(self.window, windows_sys::core::w!("StageManager.MenuOpen")).is_null()
            || self.overview.as_ref().is_some_and(|w| w.visible());
        if blocked {
            self.cancel_peek();
            return;
        }
        let mut p = POINT::default();
        if GetCursorPos(&mut p) == 0 {
            self.cancel_peek();
            return;
        }
        let target = if WindowFromPoint(p) == self.window {
            let mut at = p;
            ScreenToClient(self.window, &mut at);
            self.sidebar_preview_at(at.x, at.y)
                .filter(|key| self.peek_member(*key).is_some())
        } else {
            None
        };
        if self
            .peek_policy
            .shown()
            .is_some_and(|key| self.peek_member(key).is_none())
        {
            self.cancel_peek();
            return;
        }
        let escape = (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0;
        let decision = self.peek_policy.update(
            windows_sys::Win32::System::SystemInformation::GetTickCount64(),
            target,
            false,
            escape,
        );
        match decision {
            Some(crate::peek_model::Decision::Hide) => {
                if let Some(w) = &self.peek {
                    w.hide();
                }
            }
            Some(crate::peek_model::Decision::Show(key)) => {
                if let Some(member) = self.peek_member(key) {
                    let index = self
                        .previews
                        .iter()
                        .position(|p| p.source.handle == key.0)
                        .unwrap();
                    let mut at = p;
                    ScreenToClient(self.window, &mut at);
                    let tile = self
                        .tiles
                        .iter()
                        .find(|tile| crate::spatial_model::contains(tile.area, at.x, at.y))
                        .map(|tile| tile.area)
                        .unwrap_or_else(|| self.tile_for_preview(index));
                    let v = self.viewport();
                    let mut origin = POINT::default();
                    ClientToScreen(self.window, &mut origin);
                    let mut r = RECT::default();
                    GetWindowRect(self.window, &mut r);
                    let anchor = [
                        r.left,
                        origin.y + tile[1].max(v[1]),
                        r.right,
                        origin.y + tile[3].min(v[3]),
                    ];
                    let result = (|| -> Result<(), String> {
                        if self.peek.is_none() {
                            self.peek = Some(crate::peek::Window::new(self.window)?);
                        }
                        self.peek.as_ref().unwrap().show(
                            member,
                            self.backend,
                            anchor,
                            self.preview_sizes.hover_percent,
                        )
                    })();
                    if let Err(e) = result {
                        self.notice = e;
                        self.cancel_peek();
                    }
                }
            }
            None => {}
        }
        if !self.peek_policy.running() {
            KillTimer(self.window, 5);
        }
    }
}
