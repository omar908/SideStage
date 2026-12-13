# Guarded Show desktop and flyout blur

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the old prototype normally, then run:

```powershell
.\target\flyout-blur-fix\release\stage-manager-prototype.exe
```

The native Show desktop action is not invoked by automated tests. Policy tests use a pure gate; native interaction awaits manual acceptance.

1. Start with an empty Stage Manager, enrollment running, and a few eligible normal windows open. Include a resized Explorer window and remember its size/position. Menu is on the left and Show desktop on the right; the count/title fits below them.
2. Click Show desktop once: Windows should show the desktop and eligible minimize events should enroll/park windows through the existing pipeline. The sidebar should remain usable. Check first-minimize preview readiness and original displayed sizes.
3. Try rapid/double clicks on our Show desktop button. It should disable immediately; no second native toggle or mass restoration should occur. Once entries exist, clicking it must do nothing, even if some managed windows are currently shown. Windows' own taskbar button retains its native behavior.
4. Restore members via app headers, individual previews, and the flyout. Verify Explorer and other resized/maximized windows retain the expected layout. Stop/exit still preserves the latest layout.
5. Pause enrollment: Show desktop must stay disabled. It is also disabled if no eligible non-minimized windows exist. If a successful Shell request produces no enrollment, it stays guarded instead of blindly toggling again; inspect the desktop before an explicit Pause/Resume rearm.
6. Open the flyout: blur should cover its background and distinguish it from the clear sidebar. Images/text/selection remain opaque, and hover/collapse/Spread/context menus/Escape/outside dismissal still work. Check light/dark, inactive sidebar consistency, and transparency-off fallback.
7. Test with more windows than fit in the sidebar, and repeat the workflow after clearing the manager. Report any missing enrollment, unexpected reverse toggle, changed Explorer size, or sidebar disappearance.

## Follow-up: Add all windows and blur continuity

The toolbar label is now Add all windows, with the same guard behavior. Verify the empty-state hint and rapid-click guard remain clear. Inspect blur behind the full name list, including unselected rows/empty list space, toolbar labels, and selected-title footer. Text and source images should remain sharp/opaque. Open/close the flyout repeatedly, collapse the list, resize/scroll the sidebar, switch apps, use Escape/outside-click/context menus, and exit normally: no background-only rectangle should remain. The background must never take focus or intercept clicks. Repeat in light/dark, transparency off, DWM/WGC, and check inactive consistency.
