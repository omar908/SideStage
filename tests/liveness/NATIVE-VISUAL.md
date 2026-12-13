# Native appearance: manual checks

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally and run:

```powershell
.\target\shell-panel\release\stage-manager-prototype.exe
```

No desktop automation was used. Native appearance remains pending manual acceptance.

1. With Windows Transparency effects on, inspect the sidebar and overview over a busy/bright background. The softened backdrop should extend through the sidebar tiles and the overview monitor planes. Window preview images, including black image areas, remain opaque; composited labels stay sharp/readable. Small icon badges and native overview controls/list surfaces remain solid.
2. Switch Windows app mode between Light and Dark while the prototype is running, with overview and Diagnostics open. Check title bars, text, buttons, lists, selection, and focus. Diagnostics is deliberately solid; stock combo boxes/context menus keep Windows rendering.
3. Turn Transparency effects off, then on again. The shell should become solid without black/blank patches or lost previews; enabling it should restore the backdrop if supported. Older Windows versions or unsupported compositor configurations should stay usable and solid.
4. If available, enable a Windows contrast theme and check text/list selection/focus/disabled buttons. The background must remain solid and use contrast-theme colors. Restore your previous settings afterward.
5. If applicable, toggle Energy saver. Verify the solid fallback, then restoration after disabling it. Remote sessions should use solid backgrounds; hardware/remote coverage can remain unverified if unavailable.
6. Tab through toolbar/list/actions; use list arrow keys, Enter, Escape, and context actions. Open only remains the primary action; Open app still restores app members. Focus outlines must remain visible.
7. Test DWM and WGC previews, scrolling, Spread hover/list selection stability, closing/reopening the overview, and narrow/high-DPI layouts. Watch for flashing white backgrounds, transparent text/previews, missing controls, or stale frames introduced by the new painting path.
8. Compare idle CPU with the previous build if desired. There is no new capture timer or settings polling; Windows owns backdrop rendering. Observe the difference rather than assuming the effect is free.

Record Windows version, scaling, app color mode, Transparency effects state, preview backend, and any visual issue. Multiple-monitor and remote-session checks are optional when suitable hardware is unavailable.

## Shell panel checks

- Sidebar has no title bar or minimize/maximize/close buttons, and appears in neither the taskbar nor Alt+Tab. Overview/Diagnostics remain separate windows.
- Menu opens Pause/Resume, Diagnostics, Restore all and stop, and Restore all and exit. Right-click blank sidebar space shows the same menu; right-click an app still opens its overview. Test keyboard activation of Menu too.
- Resize the right edge and verify the reserved desktop strip follows. Maximize a normal app and confirm it fits beside the panel. Scroll enough apps to exceed the panel height, including the first/last entries; check the native scroll bar and wheel.
- Try Win+D, then Ctrl+Alt+F11 to bring the panel forward. Ctrl+Alt+F12 must restore sources without needing a taskbar entry.
- Menu → Restore all and exit must restore the latest layouts and release reserved space. Reopen normally for further testing.
