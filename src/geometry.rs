//! Bounded pre-minimize geometry history; never stores window contents/titles.
use crate::{model::SavedWindow, platform};
use std::{collections::HashMap, time::Instant};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
#[derive(Clone)]
pub struct Observation {
    pub handle: u64,
    pub pid: u32,
    pub created: u64,
    pub bounds: [i32; 4],
    pub show: u32,
    pub region: Option<crate::adaptive_layout::Region>,
    seen: Instant,
}
impl Observation {
    pub fn apply_to(&self, saved: &mut SavedWindow) -> bool {
        if self.handle != saved.hwnd
            || self.pid != saved.pid
            || self.created != saved.process_created
        {
            return false;
        }
        saved.frame = Some(self.bounds);
        saved.show = self.show;
        saved.region = self.region.clone();
        true
    }
}
#[derive(Default)]
pub struct History {
    windows: HashMap<u64, Observation>,
}
impl History {
    pub fn get(&self, h: HWND) -> Option<Observation> {
        self.windows.get(&(h as usize as u64)).cloned()
    }
    pub fn forget(&mut self, h: HWND) {
        self.windows.remove(&(h as usize as u64));
    }
    pub unsafe fn observe(&mut self, h: HWND) {
        if IsWindow(h) == 0
            || IsIconic(h) != 0
            || IsWindowVisible(h) == 0
            || GetAncestor(h, GA_ROOT) != h
        {
            return;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r) == 0
            || r.right <= r.left
            || r.bottom <= r.top
            || MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null()
        {
            return;
        }
        let handle = h as usize as u64;
        let pid = platform::pid(h);
        let created = if let Some(old) = self.windows.get(&handle).filter(|v| v.pid == pid) {
            old.created
        } else {
            if platform::candidate(h).is_none() {
                return;
            }
            let Some(created) = platform::process(pid)
                .ok()
                .and_then(|p| platform::times(p.0))
                .map(|t| t.0)
            else {
                return;
            };
            created
        };
        let mut p = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(h, &mut p) == 0 {
            return;
        }
        if self.windows.len() >= 512 && !self.windows.contains_key(&handle) {
            if let Some(old) = self
                .windows
                .iter()
                .min_by_key(|(_, v)| v.seen)
                .map(|(h, _)| *h)
            {
                self.windows.remove(&old);
            }
        }
        self.windows.insert(
            handle,
            Observation {
                handle,
                pid,
                created,
                bounds: [r.left, r.top, r.right, r.bottom],
                show: p.showCmd,
                region: {
                    let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
                    let work = platform::work_area(monitor);
                    let mut info = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(monitor, &mut info) != 0 {
                        let x = work.map(|w| w[0] - info.rcMonitor.left).unwrap_or(0);
                        let y = work.map(|w| w[1] - info.rcMonitor.top).unwrap_or(0);
                        let n = p.rcNormalPosition;
                        platform::capture_region(
                            h,
                            [n.left + x, n.top + y, n.right + x, n.bottom + y],
                            [r.left, r.top, r.right, r.bottom],
                            p.showCmd,
                        )
                        .or_else(|| {
                            self.windows
                                .get(&handle)
                                .filter(|o| o.pid == pid && o.created == created)
                                .and_then(|o| o.region.clone())
                                .filter(|region| {
                                    platform::region_matches(
                                        region,
                                        [r.left, r.top, r.right, r.bottom],
                                    )
                                })
                        })
                    } else {
                        None
                    }
                },
                seen: Instant::now(),
            },
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_bounds_apply_only_to_the_observed_process_identity() {
        let observation = Observation {
            handle: 1,
            pid: 2,
            created: 3,
            bounds: [0, 0, 1920, 1080],
            show: 3,
            region: None,
            seen: Instant::now(),
        };
        let mut saved = SavedWindow {
            hwnd: 1,
            pid: 2,
            process_created: 3,
            property: "StageManagerPrototype.test".into(),
            flags: 2,
            show: 2,
            min: [0; 2],
            max: [0; 2],
            normal: [20, 30, 820, 630],
            normal_screen: None,
            frame: None,
            region: None,
        };
        assert!(observation.apply_to(&mut saved));
        assert_eq!(saved.show, 3);
        assert_eq!(saved.frame, Some([0, 0, 1920, 1080]));
        assert_eq!(saved.normal, [20, 30, 820, 630]);
        saved.process_created = 4;
        saved.frame = None;
        assert!(!observation.apply_to(&mut saved));
        assert!(saved.frame.is_none());
    }
}
