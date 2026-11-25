//! Pointer gesture and insertion geometry, independent of native window actions.
#[derive(Clone, Debug)]
pub struct Drag {
    pub id: u64,
    pub start: [i32; 2],
    pub dragging: bool,
    pub destination: Option<(Option<u64>, i32)>,
}
impl Drag {
    pub fn new(id: u64, start: [i32; 2]) -> Self {
        Self {
            id,
            start,
            dragging: false,
            destination: None,
        }
    }
    pub fn update(
        &mut self,
        point: [i32; 2],
        threshold: [i32; 2],
        viewport: [i32; 4],
        rows: &[(u64, [i32; 4])],
    ) {
        self.dragging |= (point[0] as i64 - self.start[0] as i64).abs()
            >= threshold[0].max(1) as i64
            || (point[1] as i64 - self.start[1] as i64).abs() >= threshold[1].max(1) as i64;
        self.destination = None;
        let Some(last) = rows.last() else { return };
        if !self.dragging
            || point[0] < viewport[0]
            || point[0] >= viewport[2]
            || point[1] < viewport[1]
            || point[1] >= viewport[3]
            || point[1] > last.1[3] + 12
        {
            return;
        }
        self.destination = rows
            .iter()
            .filter(|(id, _)| *id != self.id)
            .find(|(_, r)| point[1] < r[1] + (r[3] - r[1]) / 2)
            .map(|(id, r)| (Some(*id), r[1]))
            .or(Some((None, last.1[3])));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<(u64, [i32; 4])> {
        vec![
            (1, [0, 20, 100, 80]),
            (2, [0, 90, 100, 150]),
            (3, [0, 160, 100, 220]),
        ]
    }
    #[test]
    fn clicks_stay_clicks_until_native_drag_threshold_is_crossed() {
        let mut d = Drag::new(1, [30, 40]);
        d.update([33, 43], [5, 5], [0, 20, 100, 240], &rows());
        assert!(!d.dragging);
        assert!(d.destination.is_none());
        d.update([30, 45], [5, 5], [0, 20, 100, 240], &rows());
        assert!(d.dragging);
        assert_eq!(d.destination, Some((Some(2), 90)));
        // Returning to the press point after a drag must never activate on release.
        d.update([30, 40], [5, 5], [0, 20, 100, 240], &rows());
        assert!(d.dragging);
    }
    #[test]
    fn drops_resolve_before_other_groups_or_append_and_outside_cancels() {
        let mut d = Drag::new(3, [30, 180]);
        d.update([30, 40], [4, 4], [0, 20, 100, 240], &rows());
        assert_eq!(d.destination, Some((Some(1), 20)));
        d.update([30, 110], [4, 4], [0, 20, 100, 240], &rows());
        assert_eq!(d.destination, Some((Some(2), 90)));
        d.update([30, 200], [4, 4], [0, 20, 100, 240], &rows());
        assert_eq!(d.destination, Some((None, 220)));
        for point in [[-1, 110], [101, 110], [30, 19], [30, 240], [30, 235]] {
            d.update(point, [4, 4], [0, 20, 100, 240], &rows());
            assert!(d.destination.is_none());
        }
    }
    #[test]
    fn insertion_uses_current_scrolled_geometry_and_scaled_thresholds() {
        for scale in [1., 1.25, 1.5, 2., 2.25] {
            let px = |v: f64| (v * scale).round() as i32;
            let rows = vec![
                (1, [0, -px(50.), px(100.), px(10.)]),
                (2, [0, px(20.), px(100.), px(80.)]),
                (3, [0, px(90.), px(100.), px(150.)]),
            ];
            let mut d = Drag::new(2, [px(30.), px(40.)]);
            d.update(
                [px(30.), px(120.)],
                [px(4.), px(4.)],
                [0, 0, px(100.), px(160.)],
                &rows,
            );
            assert!(d.dragging);
            assert_eq!(d.destination, Some((None, px(150.))));
        }
    }
}
