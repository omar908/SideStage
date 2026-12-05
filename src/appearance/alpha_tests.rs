//! Native pixel tests. All targets are memory DIBs or invisible fixture controls.
use super::*;

struct Buffer {
    target: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    handle: isize,
    dc: HDC,
    bounds: RECT,
}
impl Buffer {
    unsafe fn new(bounds: RECT) -> Self {
        BufferedPaintInit();
        let target = CreateCompatibleDC(null_mut());
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bounds.right.max(256),
                biHeight: -bounds.bottom.max(256),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut raw = null_mut();
        let bitmap = CreateDIBSection(target, &info, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
        assert!(!bitmap.is_null());
        let old = SelectObject(target, bitmap);
        let mut dc = null_mut();
        let handle = BeginBufferedPaint(target, &bounds, BPBF_TOPDOWNDIB, null(), &mut dc);
        assert_ne!(handle, 0);
        alpha::fill_background(handle, dc, bounds, [8, 16, 24, 80]);
        Self {
            target,
            bitmap,
            old,
            handle,
            dc,
            bounds,
        }
    }
    unsafe fn clip(&self) -> i32 {
        let saved = SaveDC(self.dc);
        IntersectClipRect(
            self.dc,
            self.bounds.left + 4,
            self.bounds.top + 6,
            self.bounds.right - 3,
            self.bounds.bottom - 5,
        );
        ExcludeClipRect(
            self.dc,
            self.bounds.left + 12,
            self.bounds.top + 14,
            self.bounds.left + 22,
            self.bounds.bottom - 12,
        );
        // Preserve a complex metaregion, then add another application clip.
        SetMetaRgn(self.dc);
        IntersectClipRect(
            self.dc,
            self.bounds.left + 2,
            self.bounds.top + 9,
            self.bounds.right - 6,
            self.bounds.bottom - 2,
        );
        saved
    }
    unsafe fn snapshot(&self) -> Vec<[u8; 4]> {
        GdiFlush();
        let mut bits = null_mut();
        let mut stride = 0;
        assert!(GetBufferedPaintBits(self.handle, &mut bits, &mut stride) >= 0);
        let mut result = Vec::new();
        for y in 0..self.bounds.bottom - self.bounds.top {
            for x in 0..self.bounds.right - self.bounds.left {
                let p = *bits.offset((y * stride + x) as isize);
                result.push([p.rgbRed, p.rgbGreen, p.rgbBlue, p.rgbReserved]);
            }
        }
        result
    }
    unsafe fn mask(&self) -> Vec<bool> {
        (self.bounds.top..self.bounds.bottom)
            .flat_map(|y| {
                (self.bounds.left..self.bounds.right).map(move |x| PtVisible(self.dc, x, y) != 0)
            })
            .collect()
    }
    unsafe fn check(&self, before: &[[u8; 4]], mask: &[bool], path: &str) -> Vec<[u8; 4]> {
        let after = self.snapshot();
        for (i, (a, b)) in after.iter().zip(before).enumerate() {
            if !mask[i] {
                assert_eq!(a, b, "{path}: changed clipped pixel {i}");
            }
        }
        after
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            EndBufferedPaint(self.handle, 0);
            SelectObject(self.target, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.target);
            BufferedPaintUnInit();
        }
    }
}
unsafe fn paint<'a>(b: &Buffer, s: &'a RefCell<Surface>) -> Paint<'a> {
    Paint {
        surface: s,
        backings: RefCell::new(vec![]),
        opaque_regions: RefCell::new(vec![]),
        dc: b.dc,
        h: null_mut(),
        ps: std::mem::zeroed(),
        buffer: b.handle,
        glass: true,
    }
}
fn bounds() -> RECT {
    RECT {
        left: 10,
        top: 20,
        right: 74,
        bottom: 84,
    }
}

#[test]
fn exact_capture_matches_native_visibility_for_complex_meta_clips_and_empty_regions() {
    unsafe {
        assert!(alpha::capture(null_mut(), bounds()).rectangles().is_empty());
        let b = Buffer::new(bounds());
        b.clip();
        for empty in [false, true] {
            let saved = SaveDC(b.dc);
            if empty {
                IntersectClipRect(b.dc, 0, 0, 0, 0);
            }
            let captured = alpha::capture(b.dc, b.bounds);
            for y in b.bounds.top..b.bounds.bottom {
                for x in b.bounds.left..b.bounds.right {
                    let contains = captured
                        .rectangles()
                        .iter()
                        .any(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
                    assert_eq!(
                        contains,
                        PtVisible(b.dc, x, y) != 0,
                        "x={x}, y={y}, empty={empty}"
                    );
                }
            }
            RestoreDC(b.dc, saved);
        }
    }
}

#[test]
fn every_explicit_alpha_operation_respects_complex_clips_and_nonzero_buffer_origins() {
    unsafe {
        for operation in [
            "set",
            "set_buffer",
            "deferred",
            "repair",
            "fade",
            "fill",
            "composite",
        ] {
            let b = Buffer::new(bounds());
            let saved = b.clip();
            if operation == "repair" {
                FillRect(b.dc, &b.bounds, GetStockObject(WHITE_BRUSH) as HBRUSH);
            }
            let before = b.snapshot();
            let mask = b.mask();
            match operation {
                "set" => alpha::set(b.handle, b.dc, b.bounds, 201),
                "set_buffer" => alpha::set_buffer(b.handle, b.dc, 201),
                "deferred" => {
                    let captured = alpha::capture(b.dc, b.bounds);
                    RestoreDC(b.dc, saved);
                    alpha::apply_captured(b.handle, &captured, 201);
                }
                "repair" => alpha::repair_drawn(b.handle, b.dc, b.bounds),
                "fade" => alpha::fade(b.handle, b.dc, b.bounds, 128),
                "fill" => alpha::fill(b.handle, b.dc, b.bounds, [10, 20, 30, 90]),
                "composite" => {
                    let source = Buffer::new(bounds());
                    alpha::fill_background(
                        source.handle,
                        source.dc,
                        source.bounds,
                        [20, 30, 40, 255],
                    );
                    assert!(alpha::composite(b.dc, source.dc, b.bounds));
                }
                _ => unreachable!(),
            }
            let after = b.check(&before, &mask, operation);
            for (i, p) in after.iter().enumerate().filter(|(i, _)| mask[*i]) {
                let expected = match operation {
                    "set" | "set_buffer" => [8, 16, 24, 201],
                    "deferred" => [8, 16, 24, 201],
                    "repair" => [255, 255, 255, 255],
                    "fade" => [4, 8, 12, 40],
                    "fill" => [10, 20, 30, 90],
                    "composite" => [20, 30, 40, 255],
                    _ => unreachable!(),
                };
                assert_eq!(*p, expected, "{operation}: visible pixel {i}");
            }
        }
    }
}

#[test]
fn parent_drawing_paths_preserve_their_clip_even_after_it_is_restored() {
    unsafe {
        for scale in [1., 1.5, 2.25] {
            for path in [
                "opaque",
                "placeholder",
                "backing",
                "frame",
                "marker",
                "fallback_text",
                "edge_hint",
                "sidebar_frame",
                "composited_text",
            ] {
                let b = Buffer::new(RECT {
                    left: 0,
                    top: 0,
                    right: (96. * scale) as i32,
                    bottom: (96. * scale) as i32,
                });
                let surface = RefCell::new(Surface::new(false));
                {
                    let mut s = surface.borrow_mut();
                    s.glass = true;
                    s.sidebar = true;
                }
                let p = paint(&b, &surface);
                let saved = b.clip();
                let before = b.snapshot();
                let mask = b.mask();
                match path {
                    "opaque" => p.opaque(b.bounds, GetStockObject(WHITE_BRUSH) as HBRUSH),
                    "placeholder" => p.placeholder(b.bounds, "Fixture"),
                    "backing" => p.backing(b.bounds, surface.borrow().panel),
                    "frame" => p.frame(
                        RECT {
                            left: 8,
                            right: b.bounds.right - 8,
                            ..b.bounds
                        },
                        GetStockObject(WHITE_BRUSH) as HBRUSH,
                    ),
                    "marker" => p.active_marker(
                        b.bounds,
                        (96. * scale) as u32,
                        GetStockObject(WHITE_BRUSH) as HBRUSH,
                    ),
                    "fallback_text" => p.fallback_text(
                        "Fixture",
                        &mut b.bounds.clone(),
                        DT_SINGLELINE | DT_VCENTER,
                        0xffffff,
                    ),
                    "edge_hint" => draw_edge_hint(
                        b.dc,
                        b.handle,
                        RECT {
                            left: 8,
                            top: 0,
                            right: 9,
                            bottom: b.bounds.bottom,
                        },
                        false,
                        0x808080,
                    ),
                    "sidebar_frame" => p.sidebar_frame(RECT {
                        left: 8,
                        top: 0,
                        right: b.bounds.right - 8,
                        bottom: b.bounds.bottom,
                    }),
                    "composited_text" => {
                        p.text("Fixture", b.bounds, DT_SINGLELINE | DT_VCENTER, 0xffffff);
                    }
                    _ => unreachable!(),
                }
                RestoreDC(b.dc, saved);
                p.restore_content_alpha();
                let after = b.check(&before, &mask, path);
                assert!(
                    after.iter().zip(&before).any(|(a, b)| a != b),
                    "{path}: did not exercise drawing"
                );
            }
        }
    }
}

#[test]
fn buffer_initialization_and_background_fill_are_explicit_unclipped_exceptions() {
    unsafe {
        let b = Buffer::new(bounds());
        b.clip();
        alpha::initialize(b.handle, 0);
        assert!(b.snapshot().iter().all(|p| p[3] == 0));
        alpha::fill_background(b.handle, b.dc, b.bounds, [12, 24, 36, 100]);
        assert!(b.snapshot().iter().all(|p| *p == [12, 24, 36, 100]));
        // Invalid buffers and empty captured regions must not fall back to opaque output.
        alpha::set(0, b.dc, b.bounds, 255);
        let saved = SaveDC(b.dc);
        IntersectClipRect(b.dc, 0, 0, 0, 0);
        let empty = alpha::capture(b.dc, b.bounds);
        RestoreDC(b.dc, saved);
        alpha::apply_captured(b.handle, &empty, 255);
        alpha::repair_drawn(0, b.dc, b.bounds);
        alpha::fade(0, b.dc, b.bounds, 255);
        assert!(b.snapshot().iter().all(|p| *p == [12, 24, 36, 100]));
    }
}

#[test]
fn owner_drawn_controls_preserve_dirty_and_child_holes_in_all_visual_states() {
    unsafe {
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            windows_sys::core::w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            260,
            64,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!owner.is_null());
        let surface = RefCell::new(Surface::new(false));
        {
            let mut s = surface.borrow_mut();
            s.glass = true;
            s.sidebar = true;
            s.custom_background = Some(crate::panel_background::Background {
                color: 0x123456,
                opacity: 40,
            });
        }
        SetPropW(owner, PROPERTY, &surface as *const RefCell<Surface> as _);
        for role in [
            "menu",
            "auto_hide",
            "desktop",
            "new_group",
            "rail",
            "add_all",
            "static",
            "list",
        ] {
            let class = match role {
                "static" => windows_sys::core::w!("STATIC"),
                "list" => windows_sys::core::w!("LISTBOX"),
                _ => windows_sys::core::w!("BUTTON"),
            };
            let kind = match role {
                "static" => ODT_STATIC,
                "list" => ODT_LISTBOX,
                _ => ODT_BUTTON,
            };
            let control = CreateWindowExW(
                0,
                class,
                wide("+ All").as_ptr(),
                WS_CHILD,
                0,
                0,
                260,
                64,
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!control.is_null());
            SendMessageW(
                control,
                WM_SETFONT,
                GetStockObject(DEFAULT_GUI_FONT) as usize,
                0,
            );
            if role == "list" {
                SendMessageW(
                    control,
                    LB_ADDSTRING,
                    0,
                    wide("Window title").as_ptr() as isize,
                );
            }
            if role == "rail" {
                for (name, value) in [
                    (windows_sys::core::w!("StageManager.Rail"), 3),
                    (windows_sys::core::w!("StageManager.GroupIcon"), 1),
                    (windows_sys::core::w!("StageManager.RailActive"), 1),
                ] {
                    SetPropW(control, name, value as HANDLE);
                }
            }
            if role == "new_group" {
                SetPropW(
                    control,
                    windows_sys::core::w!("StageManager.IconOnly"),
                    1usize as HANDLE,
                );
            }
            if role == "auto_hide" {
                SetPropW(
                    control,
                    windows_sys::core::w!("StageManager.AutoHideEnabled"),
                    1usize as HANDLE,
                );
            }
            for state in [0, ODS_FOCUS, ODS_SELECTED, ODS_DISABLED] {
                let b = Buffer::new(RECT {
                    left: 0,
                    top: 0,
                    right: 260,
                    bottom: 64,
                });
                b.clip();
                let before = b.snapshot();
                let mask = b.mask();
                let id = match role {
                    "menu" => crate::controls::DIAGNOSTICS,
                    "auto_hide" => crate::controls::SIDEBAR_AUTO_HIDE,
                    "desktop" => crate::controls::VIEW_DESKTOP,
                    "new_group" => crate::controls::NEW_GROUP,
                    "rail" => crate::controls::APP_TOGGLE,
                    _ => crate::controls::SHOW_DESKTOP,
                };
                let item = DRAWITEMSTRUCT {
                    CtlType: kind,
                    CtlID: id as u32,
                    itemID: 0,
                    itemState: state,
                    hwndItem: control,
                    hDC: b.dc,
                    rcItem: b.bounds,
                    itemData: 1,
                    ..Default::default()
                };
                assert_eq!(
                    handle(owner, WM_DRAWITEM, 0, &item as *const _ as isize),
                    Some(1)
                );
                let after = b.check(&before, &mask, role);
                assert!(
                    after.iter().zip(&before).any(|(a, b)| a != b),
                    "{role}, state={state}: no drawing"
                );
            }
            DestroyWindow(control);
        }
        RemovePropW(owner, PROPERTY);
        DestroyWindow(owner);
    }
}

#[test]
fn new_explicit_opacity_writes_cannot_bypass_the_shared_module() {
    fn scan(dir: &std::path::Path) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                scan(&path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && path.file_name().is_none_or(|n| n != "paint_alpha.rs")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(
                    !text.contains(concat!("BufferedPaint", "SetAlpha(")),
                    "Explicit opacity write outside paint_alpha: {}",
                    path.display()
                );
                if path.file_name().is_none_or(|n| n != "alpha_tests.rs") {
                    let production = text.split("#[cfg(test)]").next().unwrap();
                    assert!(
                        !production.contains(concat!("GetBuffered", "PaintBits(")),
                        "Direct buffered pixel access outside paint_alpha: {}",
                        path.display()
                    );
                }
            }
        }
    }
    scan(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
}
