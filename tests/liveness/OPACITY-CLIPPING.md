# Opacity-writing audit and regression coverage

> Backend note: WGC comparisons below are historical; current builds use DWM only.


## Root of the repeated symptom

GDI drawing and explicit buffered-alpha writes can have different clipping behavior.
Clipping only to GetClipBox preserves a bounding rectangle, not holes in a complex
clip. Deferred alpha also needs the clip from drawing time, before RestoreDC.

The earlier icon/background fixes left other opacity writers independent. The
active-marker regression reproduced an opaque stamp above the viewport. The new
matrix also reproduced theme-text writes inside an excluded clip hole before
theme rendering was isolated. These are native pixel reproductions; they do not
prove that every artifact reported on the user's desktop had the same cause.

## Shared contract

paint_alpha is the only production module calling BufferedPaintSetAlpha or
accessing buffered DIB pixels directly. Content writes use the intersection of
the requested rectangle, the DC clip bounds, the application clip, and metaregion.
Logical/device conversion handles buffered DC origins. This renderer uses MM_TEXT.

An owned Clip snapshot has private rectangles, so deferred writers cannot
manufacture or widen it. Paint::opaque captures a snapshot automatically.
Paint::finish no longer accepts caller-maintained opacity rectangles. Sidebar
icons, DWM/WGC preview backgrounds, placeholders, overview, Spread, detail/peek,
and opaque Diagnostics therefore share the same capture/finalization path.

Direct pixel operations flush pending GDI work and use actual buffer bounds and
stride. Repair and fading use captured regions; readback failure never falls
back to making an entire buffer opaque.

Theme text is rendered into a disposable transparent buffer and then alpha-blended
only through captured regions. The theme API never writes into the main surface.
This adds work during text repaint, not a repaint timer or capture loop.

Two deliberately named initialization operations are exceptions:
initialize sets the whole new buffer's alpha; fill_background writes both
premultiplied RGB and alpha even below child holes. The latter avoids giving
uninitialized black pixels background opacity. These are used only to establish
a new surface/control background; decorative frames use clipped fill instead.

## Audited paths

| Path | Shared operation / regression |
| --- | --- |
| Opaque icons, previews, placeholders | Automatic captured opacity; finalize after RestoreDC |
| Active markers, icon-rail active/focus markers, badges | Clipped set; parent and owner-draw matrices |
| Frames, inner outline rings, list focus | Per-edge clipped set; complex-hole and parent/control matrices |
| Backings and sidebar frame | Clipped RGBA fill; parent matrix |
| Hidden-edge hint | Clipped set; parent matrix and existing one-pixel hint assertions |
| Menu, auto-hide, desktop, New group icon strokes | Clipped repair; all control visual states |
| Rail counter and Add all text | Isolated theme composition; control matrix |
| Fallback text, pressed/solid controls, rows/static labels | Clipped set/buffer set; fallback and control matrices |
| Disabled text/icons | Clipped premultiplied fade; operation and disabled-control matrices |
| Surface/background initialization | Explicit whole-buffer exceptions and existing custom-opacity tests |

The source guard rejects new explicit alpha calls outside paint_alpha and direct
buffered pixel access outside its production code. It complements behavioral
tests; it cannot replace review of new rendering APIs.

## Automated validation

Run cargo test --locked --all-features. The existing CI command includes these tests.

The native memory-DIB matrices compare unchanged RGBA outside the real native
PtVisible mask, exercise complex/empty application clips and metaregions,
nonzero buffer origins, deferred finalization, 100/150/225 percent drawing scales,
and all existing owner-drawn control roles with normal/focus/pressed/disabled states.
All source windows/controls are invisible fixtures; tests do not move user windows.

Reference API semantics:
[GetClipRgn](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-getcliprgn),
[GetMetaRgn](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-getmetargn),
[GetRegionData](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-getregiondata).

## Manual follow-up

- Narrow previews: scroll active app/custom tiles behind Menu and Add all, and past
  the bottom edge. Repeat in icon rail and after expanding back to previews.
- Check normal, focused, pressed, and disabled toolbar controls; outlines and
  configured background opacity must remain legible and unchanged.
- Open flyout/Spread, hover titles and cards, scroll, and test peek.
- Repeat high DPI and left/right docking with auto-hide toggled.
- Recheck ChatGPT first activation and a normal/snapped app to retain sizing coverage.

Manual acceptance: the user tested the toolbar while scrolling, flyout/Spread,
and hover peek successfully and confirmed the black artifacts are gone. Broader
DPI, docking, and hardware combinations remain separate validation. Native pixel
tests do not establish identical behavior on every Windows/GPU configuration.
