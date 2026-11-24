//! Shared native stacked-window glyph for custom groups and group creation.
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
pub unsafe fn draw(dc: HDC, area: RECT, color: u32, add: bool) {
    let size = (area.right - area.left).min(area.bottom - area.top).max(1);
    let px = |v: i32| ((v as f64 * size as f64 / 28.).round() as i32).max(1);
    let x = area.left + (area.right - area.left - size) / 2;
    let y = area.top + (area.bottom - area.top - size) / 2;
    let old_brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
    for (ink, width) in [(0x00010101, px(3)), (color, px(1))] {
        let pen = CreatePen(PS_SOLID, width, ink);
        let old_pen = SelectObject(dc, pen);
        for r in [[3, 2, 25, 19], [1, 8, 22, 26]] {
            Rectangle(dc, x + px(r[0]), y + px(r[1]), x + px(r[2]), y + px(r[3]));
            MoveToEx(dc, x + px(r[0]), y + px(r[1] + 4), std::ptr::null_mut());
            LineTo(dc, x + px(r[2]), y + px(r[1] + 4));
        }
        if add {
            MoveToEx(dc, x + px(22), y + px(18), std::ptr::null_mut());
            LineTo(dc, x + px(22), y + px(28));
            MoveToEx(dc, x + px(17), y + px(23), std::ptr::null_mut());
            LineTo(dc, x + px(28), y + px(23));
        }
        SelectObject(dc, old_pen);
        DeleteObject(pen);
    }
    SelectObject(dc, old_brush);
}
