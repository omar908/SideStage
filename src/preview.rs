use crate::{capture::Capture, platform::Thumbnail};
use std::cell::RefCell;
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::*};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    #[default]
    Dwm,
    Wgc,
}
pub enum Renderer {
    Dwm(Thumbnail),
    Wgc {
        source: u64,
        capture: RefCell<Option<Capture>>,
        error: RefCell<Option<String>>,
    },
}
impl Renderer {
    pub fn create(backend: Backend, destination: HWND, source: HWND) -> Result<Self, String> {
        match backend {
            Backend::Dwm => Thumbnail::register(destination, source).map(Self::Dwm),
            Backend::Wgc => Ok(Self::Wgc {
                source: source as usize as u64,
                capture: RefCell::new(None),
                error: RefCell::new(None),
            }),
        }
    }
    pub fn layout(&self, area: [i32; 4], clip: [i32; 4]) {
        match self {
            Self::Dwm(t) => t.layout_clipped(area, clip),
            Self::Wgc {
                source,
                capture,
                error,
            } => {
                let visible = clip[2] > clip[0]
                    && clip[3] > clip[1]
                    && area[2] > area[0]
                    && area[3] > area[1]
                    && area[2] > clip[0]
                    && area[0] < clip[2]
                    && area[3] > clip[1]
                    && area[1] < clip[3];
                let mut capture = capture.borrow_mut();
                if !visible {
                    capture.take();
                } else if capture.is_none() && error.borrow().is_none() {
                    match Capture::start(*source) {
                        Ok(c) => *capture = Some(c),
                        Err(e) => *error.borrow_mut() = Some(e),
                    }
                }
            }
        }
    }
    pub fn status(&self) -> String {
        match self {
            Self::Dwm(_) => "DWM: Windows-composited thumbnail".into(),
            Self::Wgc { capture, error, .. } => {
                if let Some(e) = error.borrow().as_ref() {
                    return format!("WGC: {e}");
                }
                capture
                    .borrow()
                    .as_ref()
                    .map(|c| c.frames.lock().unwrap().status())
                    .unwrap_or_else(|| "WGC: capture starts when visible".into())
            }
        }
    }
    pub unsafe fn paint(&self, dc: HDC, area: [i32; 4]) {
        if let Self::Wgc { capture, .. } = self {
            let capture = capture.borrow();
            let Some(c) = capture.as_ref() else {
                return;
            };
            let f = c.frames.lock().unwrap();
            if f.pixels.is_empty() || area[2] <= area[0] || area[3] <= area[1] {
                return;
            }
            let a = crate::model::fit_aspect((f.width, f.height), area);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: f.width,
                    biHeight: -f.height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            StretchDIBits(
                dc,
                a[0],
                a[1],
                a[2] - a[0],
                a[3] - a[1],
                0,
                0,
                f.width,
                f.height,
                f.pixels.as_ptr() as _,
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
}
