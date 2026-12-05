//! The only explicit buffered-paint opacity writer.
//! Content follows the drawing DC's exact clip, captured before SaveDC/RestoreDC
//! can widen it. Initial background RGBA writes deliberately cover buffer holes.
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::Controls::*};

struct Region(HRGN);
impl Region {
    unsafe fn empty() -> Option<Self> {
        let r = CreateRectRgn(0, 0, 0, 0);
        (!r.is_null()).then_some(Self(r))
    }
}
impl Drop for Region {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}

/// All rendering uses MM_TEXT. Convert through the DC so nonzero buffered-paint
/// viewport origins and native clip/metaregion coordinates remain consistent.
/// An owned clip snapshot. Its rectangles cannot be constructed or widened by
/// callers; only capture() can create a snapshot for deferred opacity writes.
pub struct Clip {
    regions: Vec<RECT>,
}
impl Clip {
    #[cfg(test)]
    pub fn rectangles(&self) -> &[RECT] {
        &self.regions
    }
}
pub unsafe fn capture(dc: HDC, rect: RECT) -> Clip {
    Clip {
        regions: capture_rectangles(dc, rect),
    }
}
unsafe fn capture_rectangles(dc: HDC, rect: RECT) -> Vec<RECT> {
    let mut clip = RECT::default();
    if GetClipBox(dc, &mut clip) == ERROR {
        return vec![];
    }
    let mut points = [
        POINT {
            x: rect.left.max(clip.left),
            y: rect.top.max(clip.top),
        },
        POINT {
            x: rect.right.min(clip.right),
            y: rect.bottom.min(clip.bottom),
        },
    ];
    if points[1].x <= points[0].x
        || points[1].y <= points[0].y
        || LPtoDP(dc, points.as_mut_ptr(), 2) == 0
    {
        return vec![];
    }
    let Some(region) = Region::empty() else {
        return vec![];
    };
    SetRectRgn(region.0, points[0].x, points[0].y, points[1].x, points[1].y);
    let Some(part) = Region::empty() else {
        return vec![];
    };
    // The application clip and the metaregion can each contain child/dirty holes.
    // GetClipBox alone gives only their bounding rectangle.
    // A fresh memory DC may have no separate application clip or metaregion.
    // In that case the already captured GetClipBox bounds remain the limit.
    for meta in [false, true] {
        let result = if meta {
            GetMetaRgn(dc, part.0)
        } else {
            GetClipRgn(dc, part.0)
        };
        if result < 0 {
            return vec![];
        }
        if result == 1 && CombineRgn(region.0, region.0, part.0, RGN_AND) == ERROR {
            return vec![];
        }
    }
    let bytes = GetRegionData(region.0, 0, null_mut()) as usize;
    if bytes < size_of::<RGNDATAHEADER>() || bytes > 64 * 1024 * 1024 {
        return vec![];
    }
    let mut data = vec![0u32; bytes.div_ceil(size_of::<u32>())];
    if GetRegionData(region.0, bytes as u32, data.as_mut_ptr() as _) == 0 {
        return vec![];
    }
    let header = &*(data.as_ptr() as *const RGNDATAHEADER);
    let count = header.nCount as usize;
    if count > (bytes - size_of::<RGNDATAHEADER>()) / size_of::<RECT>() {
        return vec![];
    }
    let rectangles = std::slice::from_raw_parts(
        (data.as_ptr() as *const u8).add(size_of::<RGNDATAHEADER>()) as *const RECT,
        count,
    );
    rectangles
        .iter()
        .filter_map(|r| {
            let mut p = [
                POINT {
                    x: r.left,
                    y: r.top,
                },
                POINT {
                    x: r.right,
                    y: r.bottom,
                },
            ];
            (DPtoLP(dc, p.as_mut_ptr(), 2) != 0).then_some(RECT {
                left: p[0].x,
                top: p[0].y,
                right: p[1].x,
                bottom: p[1].y,
            })
        })
        .collect()
}

/// Whole-buffer initialization is intentionally independent of content clipping.
pub unsafe fn initialize(buffer: isize, alpha: u8) {
    if buffer != 0 {
        BufferedPaintSetAlpha(buffer, null(), alpha);
    }
}
pub unsafe fn apply_captured(buffer: isize, clip: &Clip, alpha: u8) {
    if buffer != 0 {
        GdiFlush();
        for r in &clip.regions {
            BufferedPaintSetAlpha(buffer, r, alpha);
        }
    }
}
pub unsafe fn set(buffer: isize, dc: HDC, rect: RECT, alpha: u8) {
    if buffer != 0 {
        apply_captured(buffer, &capture(dc, rect), alpha);
    }
}
pub unsafe fn set_buffer(buffer: isize, dc: HDC, alpha: u8) {
    let mut bounds = RECT::default();
    if buffer != 0 && GetBufferedPaintTargetRect(buffer, &mut bounds) >= 0 {
        set(buffer, dc, bounds, alpha);
    }
}

/// Synchronize GDI before direct DIB access; all offsets are relative to the
/// actual buffer bounds, never a caller's rectangle or a presumed zero origin.
unsafe fn edit(buffer: isize, regions: &[RECT], mut change: impl FnMut(&mut RGBQUAD)) -> bool {
    if buffer == 0 {
        return false;
    }
    GdiFlush();
    let mut bounds = RECT::default();
    let mut bits = null_mut();
    let mut stride = 0;
    if GetBufferedPaintTargetRect(buffer, &mut bounds) < 0
        || GetBufferedPaintBits(buffer, &mut bits, &mut stride) < 0
        || bits.is_null()
        || stride <= 0
    {
        return false;
    }
    for r in regions {
        for y in r.top.max(bounds.top)..r.bottom.min(bounds.bottom) {
            for x in r.left.max(bounds.left)
                ..r.right
                    .min(bounds.right)
                    .min(bounds.left.saturating_add(stride))
            {
                let offset =
                    (y - bounds.top) as isize * stride as isize + (x - bounds.left) as isize;
                change(&mut *bits.offset(offset));
            }
        }
    }
    true
}
pub unsafe fn repair_drawn(buffer: isize, dc: HDC, rect: RECT) {
    edit(buffer, &capture(dc, rect).regions, |p| {
        if p.rgbReserved == 0 && (p.rgbRed != 0 || p.rgbGreen != 0 || p.rgbBlue != 0) {
            p.rgbReserved = 255;
        }
    });
}
pub unsafe fn fade(buffer: isize, dc: HDC, rect: RECT, alpha: u16) {
    let alpha = alpha.min(255);
    edit(buffer, &capture(dc, rect).regions, |p| {
        p.rgbRed = (p.rgbRed as u16 * alpha / 255) as u8;
        p.rgbGreen = (p.rgbGreen as u16 * alpha / 255) as u8;
        p.rgbBlue = (p.rgbBlue as u16 * alpha / 255) as u8;
        p.rgbReserved = (p.rgbReserved as u16 * alpha / 255) as u8;
    });
}
pub unsafe fn fill(buffer: isize, dc: HDC, rect: RECT, rgba: [u8; 4]) {
    fill_regions(buffer, dc, rect, &capture(dc, rect).regions, rgba);
}
/// Background color and alpha must be initialized together even underneath
/// excluded child windows. EndBufferedPaint still clips the presentation.
pub unsafe fn fill_background(buffer: isize, dc: HDC, rect: RECT, rgba: [u8; 4]) {
    fill_regions(buffer, dc, rect, &[rect], rgba);
}
unsafe fn fill_regions(buffer: isize, dc: HDC, rect: RECT, regions: &[RECT], rgba: [u8; 4]) {
    let [red, green, blue, alpha] = rgba;
    if edit(buffer, regions, |p| {
        *p = RGBQUAD {
            rgbRed: red,
            rgbGreen: green,
            rgbBlue: blue,
            rgbReserved: alpha,
        }
    }) {
        return;
    }
    let brush = CreateSolidBrush(red as u32 | (green as u32) << 8 | (blue as u32) << 16);
    FillRect(dc, &rect, brush);
    DeleteObject(brush);
    // Allocation/readback failure must not fall back to a whole-buffer opaque stamp.
    set(buffer, dc, rect, alpha);
}

/// Theme APIs can write alpha outside their DC clip. Render them in an isolated
/// buffer, then composite only the exact captured content regions.
pub unsafe fn composite(dc: HDC, source: HDC, rect: RECT) -> bool {
    GdiFlush();
    let mut success = true;
    for r in capture(dc, rect).regions {
        let width = r.right - r.left;
        let height = r.bottom - r.top;
        success &= GdiAlphaBlend(
            dc,
            r.left,
            r.top,
            width,
            height,
            source,
            r.left,
            r.top,
            width,
            height,
            BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            },
        ) != 0;
    }
    GdiFlush();
    success
}
