//! Passive, reusable selected-window preview. It never moves or activates sources.
use crate::{
    appearance::{Paint, Style},
    platform,
    preview::{Backend, Renderer},
    spatial_model::{Member, Rect},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
};
#[derive(Default)]
pub struct DetailPreview {
    source: Option<Member>,
    renderer: Option<Renderer>,
    key: Option<(usize, u64, u64, Backend)>,
    attempted: bool,
    area: Rect,
    image: Rect,
    title: Rect,
}
impl DetailPreview {
    pub fn clear(&mut self) {
        self.renderer = None;
        self.key = None;
        self.source = None;
        self.attempted = false;
    }
    pub fn update(
        &mut self,
        destination: HWND,
        backend: Backend,
        source: Option<&Member>,
        area: Rect,
        scale: f64,
        visible: bool,
    ) {
        if !visible || source.is_none() {
            self.clear();
            return;
        }
        let source = source.unwrap();
        let key = (destination as usize, source.handle, source.token, backend);
        if self.key != Some(key) || !source.ready {
            self.renderer = None;
            self.key = Some(key);
            self.attempted = false;
        }
        if source.ready && !self.attempted {
            self.attempted = true;
            self.renderer =
                Renderer::create(backend, destination, platform::hwnd(source.handle)).ok();
        }
        self.area = area;
        self.title = [
            area[0] + 4,
            area[1] + 4,
            area[2] - 4,
            (area[1] + (48. * scale).round() as i32).min(area[3]),
        ];
        self.image = [area[0] + 3, self.title[3] + 3, area[2] - 3, area[3] - 3];
        self.source = Some(source.clone());
        if let Some(r) = &self.renderer {
            r.layout(self.image, area);
        }
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<u64> {
        self.source
            .as_ref()
            .filter(|source| source.available() && crate::spatial_model::contains(self.area, x, y))
            .map(|m| m.handle)
    }
    pub unsafe fn paint(&self, paint: &Paint<'_>, style: &Style) {
        let Some(source) = self.source.as_ref() else {
            return;
        };
        let rect = |a: Rect| RECT {
            left: a[0],
            top: a[1],
            right: a[2],
            bottom: a[3],
        };
        paint.frame(
            rect(self.area),
            if source.available() {
                style.accent()
            } else {
                style.border()
            },
        );
        paint.text(
            &source.title,
            rect(self.title),
            DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX,
            if source.available() {
                style.text()
            } else {
                style.muted()
            },
        );
        if self.image[2] <= self.image[0] || self.image[3] <= self.image[1] {
            return;
        }
        paint.opaque(rect(self.image), style.panel());
        if let Some(renderer) = &self.renderer {
            renderer.paint(paint.dc, self.image);
        } else {
            paint.text(
                if source.available() {
                    "Preview unavailable"
                } else {
                    &source.title
                },
                rect(self.image),
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                if source.available() {
                    style.text()
                } else {
                    style.muted()
                },
            );
        }
    }
}

#[cfg(test)]
mod unavailable_tests {
    use super::*;
    #[test]
    fn closed_detail_retains_its_slot_but_rejects_pointer_hits() {
        let member = Member {
            app_rule: None,
            closed: false,
            handle: 99,
            token: 0,
            title: "Application closed — Fixture".into(),
            frame: [0, 0, 800, 600],
            focused: false,
            ready: false,
        };
        let mut detail = DetailPreview::default();
        detail.update(
            std::ptr::null_mut(),
            Backend::Dwm,
            Some(&member),
            [0, 0, 300, 300],
            1.,
            true,
        );
        assert!(detail.source.is_some());
        assert_eq!(detail.area, [0, 0, 300, 300]);
        assert!(detail.hit(100, 100).is_none());
        assert!(detail.renderer.is_none());
    }
}
