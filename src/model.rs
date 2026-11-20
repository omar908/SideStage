use serde::{Deserialize, Serialize};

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
        if journal.version != 1 || journal.windows.len() > 16 {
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
