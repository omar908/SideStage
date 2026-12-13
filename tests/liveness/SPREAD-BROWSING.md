# Scrollable Spread with selected-window detail

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Status: core Spread browsing manually accepted; overflow indicators await manual acceptance.

## Behavior

Right-click an app tile/rail icon to open its flyout, then choose Spread windows. The actual spatial layout remains the default and is available through Actual layout.

- Spread uses a scrollable grid of consistently sized cards. Enrollment identity determines order; hover, focus and title changes do not reshuffle slots. Titles appear below each card.
- A larger selected-window preview shows the title and content beside the grid. In narrow flyouts it moves above the grid. The selection remains visible in the detail pane while browsing other grid rows.
- Hover selects for inspection without opening, moving, raising or focusing a source window. Clicking a grid card or the large detail preview uses the existing identity-checked Open only action. Open app remains available.
- “↑ More above” and “↓ More below” indicate overflow in the corresponding direction. Their fixed rows stay outside card hit regions, so appearing/disappearing cues do not shift cards or cover thumbnails. They disappear at the respective scroll limit and both remain absent when everything fits.
- Mouse wheel and a native scrollbar browse the grid. With grid focus, arrows, Home/End and Page Up/Down select and reveal cards; Enter opens only the selection. Tab reaches existing actions. Ordinary periodic updates preserve scroll position; closing sources clamps it safely.
- The native title list and its toggle belong to Actual layout. Spread hides them to use that space for the grid and detail pane, then restores the prior list preference when returning.
- The new detail_preview component owns at most one source renderer, keyed by destination, backend, source handle and enrollment token. It releases it on dismissal, mode change or selection change. WGC uses the existing flyout timer; offscreen grid captures are released by the existing renderer visibility policy. No new global hooks or timers are introduced.
- Source rendering limitations remain: enlarging a frozen source image does not force it to refresh.
- No sidebar/header/icon hover peek is added. App headers and rail icons keep their current click/right-click behavior. Reusing detail_preview for future peek must not automatically open the full flyout or guess which member an app header represents.

## Manual checklist

1. Open several Explorer windows with different folders and some long/similar titles. Enroll enough windows to require scrolling. Open the app flyout and select Spread windows.
2. Check card thumbnails remain useful rather than shrinking with the total count. Hover a card or its title: the large detail preview/title should change, while the actual source windows remain parked and foreground focus stays in the flyout.
3. With DWM, confirm both the selected card and large detail image render. Try overlapping sources, a terminal with changing output, and a browser (which may retain a frozen frame).
4. Scroll with wheel and scrollbar/dragging. At the top only More below should appear, in the middle both, and at the bottom only More above; neither should appear with a short list. Cues must not overlap previews or activate a source if clicked. Scroll slowly through partially visible titles and long names: labels must clip within the grid, with no text or halo entering the indicator rows. Titles and thumbnails must clip at the grid edges, without covering the detail preview or footer. Selection/detail should not jump merely because of scrolling or periodic updates. Click a partly visible card and check Open only targets the correct window.
5. Use arrows/Home/End/Page Up/Page Down from grid focus. The selected card should scroll into view; Enter opens only that window. Reopen the flyout and also click the large preview to test the same action path. Open app should retain its existing behavior.
6. Switch Actual layout / Spread repeatedly. Spatial layout, source sizes and positions remain unchanged. The prior Hide list / Show list preference returns in Actual layout. Check right-click card/detail menus and Escape/click-outside dismissal.
7. Test Left/Right docking and auto-hide; the sidebar should stay available while its flyout is open. Test at 100% and 225% scaling if available, including narrow flyouts where detail stacks above the grid.
8. Close or rename sources while the flyout is open. Selection and scroll must remain valid; clicks must never target stale identities. Dismiss/reopen repeatedly and confirm resources/previews disappear with the flyout.
9. Optionally select WGC in Diagnostics and repeat scrolling/selection to check grid and detail updates. Only visible cards plus the selected detail should need active captures.

## Automated checks

Pure tests cover non-shrinking card dimensions, stable ordering and scroll during title/focus changes, clipping and hit-testing, keyboard reveal/closing-window clamp, and mixed-scale side-by-side/stacked geometry. A hidden native fixture with unready fake sources checks passive hover, keyboard selection, preserved scrolling through updates, and identity-checked Open only from the detail pane without manipulating real source windows.
