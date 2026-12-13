//! Windows-composited DWM previews with explicit release/recreate lifecycle.
use crate::platform::Thumbnail;
use windows_sys::Win32::Foundation::HWND;

/// Own exactly one native resource. Failure leaves an empty slot that can retry.
struct Resource<T>(Option<T>);
impl<T> Resource<T> {
    fn release(&mut self) {
        self.0 = None;
    }
    fn resume(&mut self, create: impl FnOnce() -> Result<T, String>) -> Result<(), String> {
        if self.0.is_none() {
            self.0 = Some(create()?);
        }
        Ok(())
    }
}
pub struct Renderer {
    destination: HWND,
    source: HWND,
    resource: Resource<Thumbnail>,
}
impl Renderer {
    pub fn create(destination: HWND, source: HWND) -> Result<Self, String> {
        Ok(Self {
            destination,
            source,
            resource: Resource(Some(Thumbnail::register(destination, source)?)),
        })
    }
    /// Dropping Thumbnail unregisters it from DWM immediately; retain only source handles.
    pub fn release(&mut self) {
        self.resource.release();
    }
    pub fn resume(&mut self) -> Result<(), String> {
        self.resource
            .resume(|| Thumbnail::register(self.destination, self.source))
    }
    pub fn layout(&self, area: [i32; 4], clip: [i32; 4]) {
        // Painting/layout during a pause must never recreate a resource.
        if let Some(thumbnail) = &self.resource.0 {
            thumbnail.layout_clipped(area, clip);
        }
    }
    pub fn status(&self) -> String {
        if self.resource.0.is_some() {
            "DWM: Windows-composited thumbnail"
        } else {
            "DWM: preview resources released"
        }
        .into()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};
    struct Counted(Rc<Cell<usize>>);
    impl Drop for Counted {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }
    fn create(live: &Rc<Cell<usize>>) -> Result<Counted, String> {
        live.set(live.get() + 1);
        Ok(Counted(live.clone()))
    }
    #[test]
    fn repeated_pause_resume_releases_each_resource_and_never_accumulates() {
        let live = Rc::new(Cell::new(0));
        let mut slot = Resource(Some(create(&live).unwrap()));
        for _ in 0..500 {
            slot.release();
            slot.release();
            assert_eq!(live.get(), 0);
            slot.resume(|| create(&live)).unwrap();
            slot.resume(|| panic!("already resident")).unwrap();
            assert_eq!(live.get(), 1);
        }
        drop(slot);
        assert_eq!(live.get(), 0);
    }
    #[test]
    fn failed_recreation_leaves_no_resource_and_can_retry() {
        let live = Rc::new(Cell::new(0));
        let mut slot = Resource::<Counted>(None);
        assert!(slot.resume(|| Err("source unavailable".into())).is_err());
        assert_eq!(live.get(), 0);
        assert!(slot.0.is_none());
        slot.resume(|| create(&live)).unwrap();
        assert_eq!(live.get(), 1);
        slot.release();
        assert_eq!(live.get(), 0);
    }
}

#[cfg(test)]
mod native_lifecycle_tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::SIZE, Graphics::Dwm::DwmQueryThumbnailSourceSize, UI::WindowsAndMessaging::*,
    };
    struct Fixture(HWND);
    impl Drop for Fixture {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
    #[test]
    #[ignore = "Requires interactive DWM desktop; uses only invisible owned fixture windows"]
    fn native_thumbnails_are_unregistered_on_every_pause_cycle() {
        unsafe {
            let fixture = || {
                let h = CreateWindowExW(
                    0,
                    windows_sys::core::w!("STATIC"),
                    windows_sys::core::w!("SideStage resource lifecycle fixture"),
                    WS_POPUP,
                    0,
                    0,
                    200,
                    160,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                assert!(!h.is_null());
                Fixture(h)
            };
            let destination = fixture();
            let source = fixture();
            let mut renderer = Renderer::create(destination.0, source.0).unwrap();
            let mut size = SIZE::default();
            for _ in 0..100 {
                let handle = renderer.resource.0.as_ref().unwrap().0;
                assert!(DwmQueryThumbnailSourceSize(handle, &mut size) >= 0);
                renderer.release();
                assert!(
                    DwmQueryThumbnailSourceSize(handle, &mut size) < 0,
                    "DWM registration survived release"
                );
                renderer.release();
                renderer.resume().unwrap();
            }
            let last = renderer.resource.0.as_ref().unwrap().0;
            drop(renderer);
            assert!(DwmQueryThumbnailSourceSize(last, &mut size) < 0);
        }
    }
}
