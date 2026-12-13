# Anchored overview flyout

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally (Menu → Restore all and exit), then run:

```powershell
.\target\lighter-glass\release\stage-manager-prototype.exe
```

No desktop automation was run. Geometry tests cover multiple work-area/scaling configurations; native multi-monitor validation remains pending.

1. Right-click app tiles near the top and bottom of the sidebar. The overview should appear beside the selected tile with no caption/frame buttons/taskbar/Alt+Tab entry. It may shift upward near the screen bottom, and should fit the available work area. At high scaling/narrow width, check the stacked list and wrapped toolbar.
2. Select rows, scroll the window list, hover/select previews, toggle Spread, and use Open only/Open app. All actions should behave as before; internal clicks must not dismiss the flyout. No window activates merely from hovering.
3. Escape from both the list and toolbar closes the flyout. Clicking the sidebar header/Menu, another tile, another app, the desktop, or taskbar should dismiss it. The outside click should still reach its intended target. Alt+Tab to another app also dismisses it.
4. Right-click a preview and a list row. Open only/Park/Remove must remain usable, including when the context menu extends beyond the flyout. Cancel a context menu with Escape, then Escape again to dismiss the flyout. Clicking outside the native context menu should not leave a stuck flyout after focus moves away.
5. Resize the sidebar or scroll it while the flyout is open if your Windows inactive-scroll settings allow. The flyout follows its tile while visible and dismisses when that tile leaves the viewport. Remove/close the last app member and confirm the flyout hides. Reopen from another tile and check the title/list/selection belong to the new app.
6. Check both DWM and WGC, source layout preservation, menu recovery/exit, light/dark, and transparency off. Closing/dismissing an overview must not stop management or restore parked source windows. Diagnostics keeps its normal window chrome.

Record display resolution/scaling, preview backend, app name, and whether a placement, dismissal, or internal action behaved incorrectly. Native nonactivating shell widgets/context menus need manual confirmation alongside ordinary app windows.

## Reported blank list / footer cleanup

The core flyout flow was manually accepted. Retest the list fix: titles should be visible on initial opening and after reopening, selecting, hovering previews, switching apps, and renaming/closing a source. Try light/dark, transparency on/off, and enough windows to scroll. Arrow keys, Enter/Open only, Open app, and list-row context menus must still target the selected member. The bottom icon is removed; the selected window title has the full footer width.

An automated hidden-window test verifies list titles and rename updates without opening an interactive window or capturing/moving sources. Visual acceptance of opaque row rendering still needs manual confirmation.

## Collapsible list and single-click names

The prior blank-list rendering fix has been manually accepted. New behavior to test:

- Hide list / Show list appears in the toolbar in place of Close. At wide width, hiding it frees horizontal preview space; at narrow width it frees the lower list area. Escape and outside clicks still dismiss.
- Hide the list, close/reopen the flyout, open another app flyout, and rename/close an app window. The list stays collapsed until shown again during this run, and titles/selection return correctly when shown. Check both Actual layout and Spread.
- Click a name, including the already-selected row: it opens only that window and dismisses, like a preview click. Other shown windows remain shown; parked siblings stay parked.
- Use arrow keys without Enter: selection/highlight changes without activation. Enter/Open only opens one; Open app restores the app. Reopening while collapsed should have usable keyboard focus.
- Click blank space below the rows, scroll the list, drag a press outside the original row, and use right-click row menus. These should not accidentally open a window. Confirm context-menu actions still target the intended row.
- Test long titles, 225% scaling, light/dark, transparency off, and DWM/WGC. Look for old list backgrounds obscuring the expanded preview or title updates revealing a collapsed list.

## Name hover and lighter glass

- Hover names without clicking: the row, selected title, and matching preview should update, with no real window opening or keyboard focus moving. Click a name to confirm opening only that member. In Spread, hovering must not swap grid slots.
- Scroll the list while the pointer stays still and check that the visible row beneath it becomes the highlighted target. Move from a name to Open app and verify it uses that selected member. Keyboard arrows/Enter and right-click actions should remain usable.
- Over bright/busy content, check the lighter blurred background through the footer, toolbar padding, and unselected rows. Text must stay sharp/readable; selected rows and source preview images, including black regions, stay opaque.
- Repeat in light/dark and with Windows Transparency effects off. The solid fallback must keep text and controls visible. Check collapsed-list behavior, Escape/outside-click dismissal, and DWM/WGC.
