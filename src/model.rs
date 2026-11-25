use serde::{Deserialize, Serialize};
pub const MAX_MANAGED: usize = 128;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SavedWindow {
    pub hwnd: u64,
    pub pid: u32,
    pub process_created: u64,
    pub property: String,
    pub flags: u32,
    pub show: u32,
    pub min: [i32; 2],
    pub max: [i32; 2],
    pub normal: [i32; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_screen: Option<[i32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<[i32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<crate::adaptive_layout::Region>,
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Journal {
    pub version: u32,
    pub windows: Vec<SavedWindow>,
}

impl Journal {
    pub fn fresh() -> Self {
        Self {
            version: 1,
            windows: Vec::new(),
        }
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let journal: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if journal.version != 1 || journal.windows.len() > MAX_MANAGED {
            return Err("Unsupported or oversized recovery journal".into());
        }
        if journal
            .windows
            .iter()
            .any(|w| !w.property.starts_with("StageManagerPrototype."))
        {
            return Err("Invalid window identity marker".into());
        }
        Ok(journal)
    }
}

pub fn fit_aspect(source: (i32, i32), area: [i32; 4]) -> [i32; 4] {
    let width = (area[2] - area[0]).max(1);
    let height = (area[3] - area[1]).max(1);
    let scale = (width as f64 / source.0.max(1) as f64).min(height as f64 / source.1.max(1) as f64);
    let w = ((source.0.max(1) as f64 * scale).round() as i32).min(width);
    let h = ((source.1.max(1) as f64 * scale).round() as i32).min(height);
    let x = area[0] + (width - w) / 2;
    let y = area[1] + (height - h) / 2;
    [x, y, x + w, y + h]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnails_keep_aspect_and_fit_mixed_dpi_areas() {
        for scale in [1., 1.25, 1.5, 2., 2.25] {
            let a = [10, 20, (300. * scale) as i32, (200. * scale) as i32];
            for size in [(1920, 1080), (800, 1600), (0, 0)] {
                let r = fit_aspect(size, a);
                assert!(r[0] >= a[0] && r[1] >= a[1] && r[2] <= a[2] && r[3] <= a[3]);
            }
        }
        assert_eq!(
            fit_aspect((1920, 1080), [0, 0, 320, 200]),
            [0, 10, 320, 190]
        );
    }
    #[test]
    fn recovery_refuses_unknown_schema_and_unrelated_properties() {
        assert!(Journal::decode(br#"{"version":2,"windows":[]}"#).is_err());
        let entry = SavedWindow {
            hwnd: 1,
            pid: 2,
            process_created: 3,
            property: "OtherApp".into(),
            flags: 0,
            show: 1,
            min: [0; 2],
            max: [0; 2],
            normal: [0, 0, 800, 600],
            normal_screen: None,
            frame: None,
            region: None,
        };
        let mut journal = Journal::fresh();
        journal.windows.push(entry);
        assert!(Journal::decode(&serde_json::to_vec(&journal).unwrap()).is_err());
        journal.windows[0].property = "StageManagerPrototype.test".into();
        let roundtrip = Journal::decode(&serde_json::to_vec(&journal).unwrap()).unwrap();
        assert_eq!(roundtrip.windows, journal.windows);
    }
}

/// Never retire the thumbnail (and its rescue controls) until restoration succeeds.
pub fn remove_preview<T>(
    items: &mut Vec<T>,
    selected: &mut usize,
    restore: impl FnOnce(&T) -> Result<(), String>,
) -> Result<(), String> {
    let item = items.get(*selected).ok_or("Select a preview first")?;
    restore(item)?;
    items.remove(*selected);
    *selected = (*selected).min(items.len().saturating_sub(1));
    Ok(())
}

#[cfg(test)]
mod preview_removal_tests {
    use super::remove_preview;
    #[test]
    fn failed_restoration_keeps_preview_and_success_frees_a_slot() {
        let mut previews = vec![10, 20, 30, 40];
        let mut selected = 3;
        assert!(remove_preview(&mut previews, &mut selected, |_| Err(
            "restore failed".into()
        ))
        .is_err());
        assert_eq!(previews, vec![10, 20, 30, 40]);
        assert_eq!(selected, 3);
        remove_preview(&mut previews, &mut selected, |source| {
            assert_eq!(*source, 40);
            Ok(())
        })
        .unwrap();
        assert_eq!(previews, vec![10, 20, 30]);
        assert_eq!(selected, 2);
        previews.push(50);
        assert_eq!(previews.len(), 4);
        while !previews.is_empty() {
            remove_preview(&mut previews, &mut selected, |_| Ok(())).unwrap();
        }
        assert_eq!(selected, 0);
        assert!(remove_preview(&mut previews, &mut selected, |_| Ok(())).is_err());
    }
}

/// Latest working geometry must belong to the same recovery identity.
pub fn working_placement(
    original: &SavedWindow,
    latest: Option<&SavedWindow>,
) -> Result<SavedWindow, String> {
    let chosen = latest.unwrap_or(original);
    if chosen.hwnd != original.hwnd
        || chosen.pid != original.pid
        || chosen.process_created != original.process_created
        || chosen.property != original.property
    {
        return Err("Working placement does not match managed identity".into());
    }
    Ok(chosen.clone())
}
#[cfg(test)]
mod working_placement_tests {
    use super::*;
    #[test]
    fn latest_layout_is_separate_from_recovery_and_rejects_recycled_sources() {
        let original = SavedWindow {
            hwnd: 1,
            pid: 2,
            process_created: 3,
            property: "StageManagerPrototype.test".into(),
            flags: 0,
            show: 1,
            min: [0; 2],
            max: [0; 2],
            normal: [10, 20, 810, 620],
            normal_screen: None,
            frame: None,
            region: None,
        };
        let mut latest = original.clone();
        latest.normal = [100, 200, 1100, 900];
        latest.show = 3;
        assert_eq!(working_placement(&original, Some(&latest)).unwrap(), latest);
        assert_eq!(
            working_placement(&original, None).unwrap().normal,
            [10, 20, 810, 620]
        );
        assert_eq!(original.show, 1);
        for field in 0..4 {
            let mut wrong = latest.clone();
            match field {
                0 => wrong.hwnd += 1,
                1 => wrong.pid += 1,
                2 => wrong.process_created += 1,
                _ => wrong.property.push('x'),
            };
            assert!(working_placement(&original, Some(&wrong)).is_err());
        }
    }
}

/// Pixel scroll bounds shared by wheel, scrollbar, and reveal-selection actions.
pub fn scroll_limit(count: usize, card_height: i32, viewport_height: i32) -> i32 {
    (count as i32 * card_height - viewport_height.max(0)).max(0)
}
#[cfg(test)]
mod list_tests {
    use super::*;
    #[test]
    fn large_lists_scroll_without_shrinking_and_journal_capacity_matches() {
        assert_eq!(scroll_limit(0, 200, 500), 0);
        assert_eq!(scroll_limit(2, 200, 500), 0);
        assert_eq!(scroll_limit(30, 200, 500), 5500);
        let entry = SavedWindow {
            hwnd: 1,
            pid: 2,
            process_created: 3,
            property: "StageManagerPrototype.test".into(),
            flags: 0,
            show: 1,
            min: [0; 2],
            max: [0; 2],
            normal: [0, 0, 800, 600],
            normal_screen: None,
            frame: None,
            region: None,
        };
        let mut journal = Journal::fresh();
        journal.windows = vec![entry; MAX_MANAGED];
        assert!(Journal::decode(&serde_json::to_vec(&journal).unwrap()).is_ok());
        journal.windows.push(journal.windows[0].clone());
        assert!(Journal::decode(&serde_json::to_vec(&journal).unwrap()).is_err());
    }
}

/// Undo a minimize action while retaining whether it was maximized beforehand.
pub fn before_minimize(saved: &mut SavedWindow) {
    if matches!(saved.show, 2 | 6 | 7 | 11) {
        saved.show = if saved.flags & 2 != 0 { 3 } else { 1 };
    }
    saved.flags &= !2;
}
#[cfg(test)]
mod minimize_tests {
    use super::*;
    #[test]
    fn minimize_enrollment_preserves_normal_or_maximized_layout() {
        let mut saved = SavedWindow {
            hwnd: 1,
            pid: 2,
            process_created: 3,
            property: "StageManagerPrototype.test".into(),
            flags: 2,
            show: 2,
            min: [0; 2],
            max: [0; 2],
            normal: [10, 20, 810, 620],
            normal_screen: Some([370, 20, 1170, 620]),
            frame: None,
            region: None,
        };
        before_minimize(&mut saved);
        assert_eq!(saved.show, 3);
        assert_eq!(saved.flags, 0);
        assert_eq!(saved.normal_screen, Some([370, 20, 1170, 620]));
        saved.show = 2;
        before_minimize(&mut saved);
        assert_eq!(saved.show, 1);
        saved.show = 3;
        before_minimize(&mut saved);
        assert_eq!(saved.show, 3);
    }
}

/// Normal/snap geometry comes from the displayed frame, while maximization keeps
/// its separate restore rectangle so unmaximizing later still works normally.
pub fn restoration_screen(saved: &SavedWindow) -> Option<[i32; 4]> {
    if saved.show == 3 {
        saved.normal_screen
    } else {
        saved.frame.or(saved.normal_screen)
    }
}
#[cfg(test)]
mod frame_tests {
    use super::*;
    #[test]
    fn snap_frame_and_maximized_restore_rectangle_are_independent() {
        let mut saved = SavedWindow {
            hwnd: 1,
            pid: 2,
            process_created: 3,
            property: "StageManagerPrototype.test".into(),
            flags: 0,
            show: 1,
            min: [0; 2],
            max: [0; 2],
            normal: [50, 50, 850, 650],
            normal_screen: Some([50, 50, 850, 650]),
            frame: Some([960, 0, 1920, 1080]),
            region: None,
        };
        assert_eq!(restoration_screen(&saved), saved.frame);
        saved.show = 3;
        assert_eq!(restoration_screen(&saved), saved.normal_screen);
        assert_eq!(saved.frame, Some([960, 0, 1920, 1080]));
    }
}

#[cfg(test)]
mod adaptive_compatibility_tests {
    use super::*;
    #[test]
    fn old_pixel_only_placements_still_load_without_relative_metadata() {
        let saved: SavedWindow = serde_json::from_str(r#"{"hwnd":1,"pid":2,"process_created":3,"property":"StageManagerPrototype.test","flags":0,"show":1,"min":[0,0],"max":[0,0],"normal":[100,100,900,700]}"#).unwrap();
        assert!(saved.region.is_none());
        assert_eq!(saved.normal, [100, 100, 900, 700]);
    }
}
