//! Windows-composited DWM previews. Hidden layouts hide native thumbnails.
use crate::platform::Thumbnail;
use windows_sys::Win32::Foundation::HWND;
pub struct Renderer(Thumbnail);
impl Renderer {
    pub fn create(destination: HWND, source: HWND) -> Result<Self, String> {
        Thumbnail::register(destination, source).map(Self)
    }
    pub fn layout(&self, area: [i32; 4], clip: [i32; 4]) {
        self.0.layout_clipped(area, clip);
    }
    pub fn status(&self) -> String {
        "DWM: Windows-composited thumbnail".into()
    }
}
