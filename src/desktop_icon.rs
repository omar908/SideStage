//! Desktop/return glyph shared by both sidebar header layouts.
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
pub unsafe fn draw(dc: HDC, area: RECT, color: u32, returning: bool) {
    let size = (area.right - area.left).min(area.bottom - area.top).max(1);
    let px = |v: i32| ((v as f64 * size as f64 / 28.).round() as i32).max(1);
    let x = area.left + (area.right - area.left - size) / 2;
    let y = area.top + (area.bottom - area.top - size) / 2;
    let brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
    for (ink, width) in [(0x00010101, px(3)), (color, px(1))] {
        let pen = CreatePen(PS_SOLID, width, ink);
        let old = SelectObject(dc, pen);
        Rectangle(dc, x + px(3), y + px(4), x + px(25), y + px(20));
        MoveToEx(dc, x + px(14), y + px(20), std::ptr::null_mut());
        LineTo(dc, x + px(14), y + px(25));
        MoveToEx(dc, x + px(8), y + px(25), std::ptr::null_mut());
        LineTo(dc, x + px(20), y + px(25));
        if returning {
            MoveToEx(dc, x + px(20), y + px(12), std::ptr::null_mut());
            LineTo(dc, x + px(8), y + px(12));
            MoveToEx(dc, x + px(12), y + px(8), std::ptr::null_mut());
            LineTo(dc, x + px(8), y + px(12));
            LineTo(dc, x + px(12), y + px(16));
        }
        SelectObject(dc, old);
        DeleteObject(pen);
    }
    SelectObject(dc, brush);
}
