//! Group header/icon dragging never activates or moves source windows on drop.
use super::*;
const TIMER: usize = 6;
impl App {
    unsafe fn drag_point(&self) -> [i32; 2] {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        ScreenToClient(self.window, &mut p);
        [p.x, p.y]
    }
    unsafe fn update_group_drag(&mut self, point: [i32; 2]) {
        let rows = self
            .tiles
            .iter()
            .filter_map(|t| crate::custom_groups::id(&t.key).map(|id| (id, t.area)))
            .collect::<Vec<_>>();
        let viewport = self.viewport();
        let threshold = [
            GetSystemMetricsForDpi(SM_CXDRAG, GetDpiForWindow(self.window).max(96)),
            GetSystemMetricsForDpi(SM_CYDRAG, GetDpiForWindow(self.window).max(96)),
        ];
        if let Some(drag) = self.group_drag.as_mut() {
            drag.update(point, threshold, viewport, &rows);
        }
        if let Some(drag) = self.group_drag.as_ref().filter(|d| d.dragging) {
            if !self.drag_preview_attempted {
                self.drag_preview_attempted = true;
                if let Some(tile) = self
                    .tiles
                    .iter()
                    .find(|t| crate::custom_groups::id(&t.key) == Some(drag.id))
                {
                    let area = crate::spatial_model::intersection(tile.area, viewport);
                    self.drag_preview = crate::drag_preview::Window::new(self.window, area).ok();
                }
            }
            if let Some(preview) = &self.drag_preview {
                preview.follow([point[0] - drag.start[0], point[1] - drag.start[1]]);
            }
        }
        InvalidateRect(self.window, null(), 0);
    }
    pub(super) unsafe fn cancel_group_drag(&mut self) {
        self.group_drag = None;
        self.drag_preview.take();
        self.drag_preview_attempted = false;
        for button in self.app_controls.values() {
            button.set_hint_active(true);
        }
        KillTimer(self.window, TIMER);
        if GetCapture() == self.window {
            ReleaseCapture();
        }
        InvalidateRect(self.window, null(), 0);
    }
    pub(super) unsafe fn paint_group_drop(&self, paint: &crate::appearance::Paint<'_>) {
        if let Some((_, y)) = self.group_drag.as_ref().and_then(|d| d.destination) {
            let v = self.viewport();
            let rect = RECT {
                left: v[0] + self.px(8),
                top: y - self.px(2),
                right: v[2] - self.px(8),
                bottom: y + self.px(2),
            };
            paint.opaque(rect, GetStockObject(BLACK_BRUSH) as HBRUSH);
            let inner = RECT {
                left: rect.left + 1,
                top: rect.top + 1,
                right: rect.right - 1,
                bottom: rect.bottom - 1,
            };
            paint.opaque(inner, self.visuals.accent());
        }
    }
}
pub(super) unsafe fn handle(
    ptr: *const RefCell<App>,
    h: HWND,
    msg: u32,
    w: WPARAM,
    _l: LPARAM,
) -> Option<LRESULT> {
    if msg == crate::sections::GROUP_DRAG_BEGIN {
        let mut app = (*ptr).try_borrow_mut().ok()?;
        if !app.app_mode || app.custom_groups.order != crate::custom_groups::Order::Manual {
            return Some(0);
        }
        let id = app
            .app_controls
            .iter()
            .find(|(_, b)| b.handle == w as HWND)
            .and_then(|(key, _)| crate::custom_groups::id(key));
        let Some(id) = id else { return Some(0) };
        let point = app.drag_point();
        app.cancel_peek();
        app.set_sidebar_hover(None);
        for button in app.app_controls.values() {
            button.set_hint_active(false);
        }
        app.group_drag = Some(crate::group_drag::Drag::new(id, point));
        SetCapture(h);
        if GetCapture() != h {
            app.cancel_group_drag();
            return Some(0);
        }
        SetFocus(h);
        SetTimer(h, TIMER, 50, None);
        return Some(1);
    }
    if !matches!(
        msg,
        WM_MOUSEMOVE | WM_LBUTTONUP | WM_CAPTURECHANGED | WM_CANCELMODE | WM_KEYDOWN | WM_TIMER
    ) {
        return None;
    }
    let mut app = (*ptr).try_borrow_mut().ok()?;
    app.group_drag.as_ref()?;
    match msg {
        WM_MOUSEMOVE => {
            let point = app.drag_point();
            app.update_group_drag(point);
            Some(0)
        }
        WM_LBUTTONUP => {
            let point = app.drag_point();
            app.update_group_drag(point);
            let drag = app.group_drag.take()?;
            app.cancel_group_drag();
            if drag.dragging {
                if let Some((before, _)) = drag.destination {
                    match app.custom_groups.move_before(drag.id, before) {
                        Ok(true) => app.save_preferences(),
                        Ok(false) => {}
                        Err(e) => app.notice = e,
                    }
                }
            } else if app
                .tile_at(point[0], point[1])
                .as_deref()
                .and_then(crate::custom_groups::id)
                == Some(drag.id)
            {
                if let Err(e) = app.activate_app(&crate::custom_groups::key(drag.id), None) {
                    app.notice = e;
                }
            }
            app.layout();
            Some(0)
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            app.cancel_group_drag();
            Some(0)
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            app.cancel_group_drag();
            Some(0)
        }
        WM_TIMER if w == TIMER => {
            if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                app.cancel_group_drag();
                return Some(0);
            }
            let point = app.drag_point();
            if app.group_drag.as_ref().is_some_and(|d| d.dragging) {
                let v = app.viewport();
                if point[0] >= v[0] && point[0] < v[2] && point[1] >= v[1] && point[1] < v[3] {
                    let mut delta = if point[1] < v[1] + app.px(24) {
                        -app.px(12)
                    } else if point[1] > v[3] - app.px(24) {
                        app.px(12)
                    } else {
                        0
                    };
                    if delta > 0
                        && app
                            .tiles
                            .iter()
                            .filter(|t| crate::custom_groups::id(&t.key).is_some())
                            .all(|t| t.area[3] <= v[3])
                    {
                        delta = 0;
                    }
                    if delta != 0 {
                        let next = app.scroll + delta;
                        app.scroll_to(next);
                    }
                }
            }
            app.update_group_drag(point);
            Some(0)
        }
        _ => None,
    }
}
