# Individual sidebar preview clicks

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally through Menu → Restore all and exit, then run:

```powershell
.\target\sidebar-clicks\release\stage-manager-prototype.exe
```

No desktop automation was run. Native acceptance is pending.

1. Enroll several windows from app B, and a window from app A. With A shown and B parked, click a visible individual B preview: only that B member should open; A remains shown and B siblings stay parked.
2. Click B's app header, icon, or empty tile background: all managed B members open and the previous shown managed set parks. Minimize remains per-window.
3. Hover individual previews: a clear outline and matching window title in the top header appear. No real window activates or moves, and preview positions/stacking stay unchanged. Moving to the app header/Menu/blank space or leaving the sidebar clears the hover and restores the app/window count.
4. Use three partly overlapping members. Click exposed portions of different members, then activate different members through the overview and repeat. What you see in front at the click point must match the window opened, under both DWM and WGC. Hover must never cycle or reorder them. Use the overview/list for fully covered members.
5. Scroll with the pointer stationary over a preview, resize the panel, and add/remove/close windows while hovering. The outline/title should update to the current preview; clipped content above the viewport must never catch a click. Test the first/last partially visible tiles.
6. Test long titles, light/dark, transparency on/off, and high display scaling. Titles may ellipsize in the compact header. Preview images stay opaque, with the normal menu and recovery shortcuts available.
7. Right-click any sidebar preview/header: the app overview should still open. Its individual-window actions and Spread layout should remain unchanged.

Record the preview backend, scaling, app/window titles involved, and the expected versus actual target if a click selects the wrong member.
