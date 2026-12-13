# App tiles and spatial overview: manual usage checks

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally. Run:

```powershell
.\target\overview-selection\release\stage-manager-prototype.exe
```

No desktop automation was run. Geometry tests cover multiple/negative-origin
monitor arrangements; real multiple-monitor hardware is not yet validated.

1. Minimize two or more windows from one app and windows from another. One tile
   per app shows icon/count and a miniature remembered layout. The sidebar Menu contains
   Pause/Resume, Restore all/stop, Diagnostics, and Restore all/exit. Custom-group controls are absent.
2. Click an app header/icon/empty tile background: all managed members restore, last-used member
   gets focus, previous shown managed app parks. Unmanaged windows stay alone.
   Minimize one member: only it parks; others remain shown. Check partial counts.
3. Right-click a tile/header: borderless spatial flyout opens beside the app tile. Verify remembered
   on-screen placement, not current off-screen parking coordinates. Open/close or anchored repositioning must not move/focus source windows.
4. Hover an exposed window: its preview comes forward/highlights and its title
   appears below. Fully covered members are reachable with Spread windows.
   Switching Spread/Actual layout changes only previews. Click a window: open only
   that member; overview dismisses. No accidental hover activation.
5. Keep app A shown and app B parked. In B's overview, hover B2 and use Open only
   (also test right-click window → Open only this window). Only B2 restores/focuses;
   A stays shown, B1/B3 remain parked. B2 stays in B's tile; partial counts agree.
   Then click B's tile: all B restores and A parks normally.
6. Right-click a preview → Park this window / Remove from sidebar. Verify only
   that source is affected, app stays open on removal, counts and selection update.
   Close a source externally while the overview/menu is open: stale selection must
   not affect a different or newly enrolled window. Empty overview is harmless.
7. Close overview with X, Close, Escape; sidebar keeps running. Reopen repeatedly
   without ghost windows/extra captures. Pause enrollment and minimize a managed
   member normally; app restore-all should still show it when requested.
8. Try narrow overview widths/normal display scale: toolbar wraps and canvas stays
   usable. Scroll partially visible sidebar tiles: previews cannot overlap the
   fixed toolbar or neighboring tiles. Tab/Space work for native app header buttons.
9. Diagnostics still supports manual Add/Refresh, backend switching, placement,
   metrics and monitor selection. Compare WGC if useful; opening an overview adds
   its own visible preview sessions. Closing it releases those sessions. Source
   liveness remains application-dependent; no power benchmark is claimed.
10. Test first-minimize readiness, full-size parking, latest-layout removal/Stop/
    normal exit again through app actions. Original crash/watchdog and display
    topology recovery remain separate validation work.

Record whether app tiles feel lean, how easy overlap selection is, and whether
Open only feels natural. No permanent standalone extraction or custom-group UX
is included in this iteration.

## Overview refinement checks

- Use arrow keys to select fully overlapping windows from the title list. Each selection highlights/raises only its preview; no real window activates. The selected title matches the selection.
- Use arrow keys in the list, then Enter or Open only. Only the selected window opens; Open app restores all app members.
- Right-click a list row and verify Open only, Park, and Remove target that row, including an unselected row.
- Resize below 700 logical pixels: the list moves below the desktop. Test high DPI, long titles, scrolling many members, closing members while open, and switching backend.
- Confirm app-tile click still opens the whole app; hover and Spread do not move source windows.

- Spread stability regression: move the pointer repeatedly across spread previews and select different list rows. Windows should retain their grid slots while selection changes.
