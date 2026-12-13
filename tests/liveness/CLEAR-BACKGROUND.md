# Clear background / local blur prototype

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the old build through Menu → Restore all and exit, then run:

```powershell
.\target\clear-background\release\stage-manager-prototype.exe
```

Main is updated at 57fa951. This experiment is on codex/clear-background. No interactive desktop automation was run; tests use hidden windows and memory bitmaps only.

1. **Clear area:** put a busy image/window behind the sidebar if convenient. Empty tile areas, monitor-plane gaps, and flyout empty regions should be clear and unblurred. Small backings behind labels, actions, the footer, and actual list rows may blur/tint for readability. Opaque selected rows and icon badges are intentional.
2. **Inactive:** with the sidebar shown, repeatedly click another app and return. Its clear background and local backings should remain consistent instead of becoming a full grey panel. The flyout should still dismiss on deactivation as designed.
3. **DWM:** enroll several windows and verify live thumbnails still render at full opacity, including black image regions. Click individual previews, app headers, and clear empty tile space. Respectively these should open only a member, open its app, and open its app. Transparent space must not unexpectedly click through to underlying applications. Blank flyout space must not close or accidentally open a member.
4. **Flyout:** check hover/name highlighting, click-to-open-only, Open app, right-click menus, Collapse/Show list, Spread stability, Escape, and outside dismissal. No backing should obscure a preview or leave a stale blurred rectangle when the list is hidden or geometry changes.
5. **Diagnostics:** Menu → Diagnostics should report "clear background + local compositor blur" after first paint. If it reports tinted backings or a solid fallback, record that text and your Windows build/scaling; API success alone does not prove the visual effect rendered correctly.
6. **Fallbacks:** switch light/dark and Windows Transparency effects on/off while running. If available test contrast themes and energy saver. Solid fallback should stay readable; returning to transparency should restore the experiment without blank text or invalid previews.
7. **Other checks:** compare WGC after DWM, resize/scroll, close/reopen flyouts repeatedly, and test native source layout preservation and normal Restore all/exit. Observe idle CPU/GPU versus the previous build; local blur still has compositor cost even without an app-owned capture loop.

Record resolution/scaling, Windows build, DWM/WGC backend, appearance-path text, focused/inactive difference, and expected versus actual clicks. Multiple monitors and remote sessions remain optional hardware checks.
