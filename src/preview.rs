use crate::{capture::Capture, platform::Thumbnail};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::*};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Dwm,
    Wgc,
}
pub enum Renderer {
    Dwm(Thumbnail),
    Wgc(Capture),
}
impl Renderer {
    pub fn create(backend: Backend, destination: HWND, source: HWND) -> Result<Self, String> {
        match backend {
            Backend::Dwm => Thumbnail::register(destination, source).map(Self::Dwm),
            Backend::Wgc => Capture::start(source as usize as u64).map(Self::Wgc),
        }
    }
    pub fn layout(&self, area: [i32; 4]) {
        if let Self::Dwm(t) = self {
            t.layout(area);
        }
    }
    pub fn status(&self) -> String {
        match self {
            Self::Dwm(_) => "DWM: Windows-composited thumbnail".into(),
            Self::Wgc(c) => c.frames.lock().unwrap().status(),
        }
    }
    pub unsafe fn paint(&self, dc: HDC, area: [i32; 4]) {
        if let Self::Wgc(c) = self {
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
