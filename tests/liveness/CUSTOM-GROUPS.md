# Shared custom groups and saved layouts

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Status: implemented; manual testing pending on codex/custom-group-layouts.

## Manual acceptance

1. Start with several ordinary windows (e.g. two Explorer windows and a terminal). Menu → Custom groups → Create group from visible windows. Review selections, name the group Work, and create it. Windows must not move. App tiles remain present. Only eligible on-screen windows on the sidebar monitor are listed.
2. Arrange one shared window differently and create Research, including that window and another app. Click Work, then Research. Each must restore its own placement and size, including snapped/maximized windows. Unmanaged windows stay untouched. Switching groups parks other shown managed windows through the normal switching path.
3. Move/resize Work’s shown windows. Switch directly to Research and back without manually saving. Work must use the updated layout; Research must retain its own arrangement. Repeat when switching with an app/group header and normal Stop/exit. Individual preview clicks now add/open members in the active group instead of leaving it. Manual Save current layout remains an immediate save. Adding an already-present member must not overwrite either snapshot.
4. Activate Work, then click an individual preview in an app tile and in Research’s flyout. That one window must join Work and open without parking Work’s existing windows. Research’s membership/layout stays unchanged. Click an already-included member: no duplicates. With no active custom group, a preview still opens only that window. Header/empty space opens the whole group. Right-click opens its flyout; test the title list, Spread, Open only, and Open group.
5. Use the visible ⋯ menu in preview and rail modes; open Edit members. Check a new managed or visible window and uncheck an existing member. Apply must change only membership; retained entries keep their snapshot. Repeat with Cancel/X and an empty selection. In the flyout, hover/select a name and click Remove: it must not open or close the actual window, and must remove only this membership. Check after scrolling and collapsing/reopening the list. Also use Group actions… in the flyout to open Edit members. From a flyout window menu, Add to custom group, then select an existing group. The window must remain in its app tile and other groups. Remove from this group must remove only that membership. Use another group to confirm its copy still works.
6. Minimize a member while Work is active: it must disappear only from Work, remain in its app and Research, and be parked normally. Minimize an unrelated window: app grouping only. Minimize Work’s last member, then add another by clicking a preview; the empty active group must remain usable. Explicit Park group must keep membership.
7. Stop managing a window from a flyout. It should restore at its latest layout, remain open, and disappear from app tiles and every custom group. Minimize it again: automatic app grouping returns, without recreating removed memberships.
7. Delete a group from Menu → Custom groups → its name. Its windows must remain managed and other groups unchanged. Park group affects only its available members. Close window is separate and sends the application’s ordinary close request (including any unsaved-work prompt).
8. Close a grouped source normally. Its saved entry remains marked Unavailable and must never render/activate a replacement window with a recycled handle. Remove the unavailable membership from the flyout or delete the group. Open group restores only the remaining valid members.
9. Exit Stage Manager normally with grouped windows still running, restart, and click a saved group. Still-existing sources should reconnect safely; already-closed sources remain unavailable. Names and each group’s layout must persist; no programs are relaunched. Rebooted/recreated windows require explicit adding again.
10. Move a Work window, switch to its app by clicking the app header, and verify the original app placement and miniature arrangement return. Switch back to Work: its own adjusted placement must return. Repeat after normal exit/restart. Activate groups in a different order and verify Active is first, recent groups follow, separators are visible, and hover does not reorder anything.
11. Repeat in preview and icon-rail layouts, Left/Right docking, auto-hide, and WGC if desired. Scroll with enough tiles that both group and app copies enter/leave the viewport. No duplicate-position thumbnail glitches or renderers left behind on exit. Test group dialog Apply/Cancel/X and verify sidebar interaction remains available.
11. If multiple monitors are available, create a group spanning monitors and test negative origins/scaling; disconnect a source monitor before restoring to check that the saved window returns to a visible work area.

## Automated coverage

Shared membership/removal, explicit layout updates, independent arrangements, serialization, identity rejection, cross-session recovery identity rebasing, off-screen placement fallback, active-group autosave isolation, atomic checklist membership edits, real native checkbox state, row-level Remove routing, independent app-layout persistence, scoped minimize removal, and manual-default ordering, bounded moves, independent recent history, ordering-mode roundtrips, legacy preference migration, and recent-group ordering have regression tests. Existing app switching, source recovery, sidebar/flyout, docking, appearance, and picker tests remain enabled. Tests do not manipulate real user windows.

## Header creation and closed-source regression checks

- Use New group from the top controls at wide and minimum preview widths and in icon-rail mode. Confirm the same visible-window checklist opens, and Cancel/X leaves existing groups unchanged. The compact rail has a dedicated New group header row.
- Check the stacked-window group glyph in preview headers, rail entries, and the compact New group action. Groups with no available windows must retain a group glyph rather than borrowing an app icon.
- Create a group with VS Code or another app, then fully close that app. Keep the group: its saved slot must remain in place and say Application closed. Hovering and clicking the old slot must not raise/reorder/activate another preview or open a peek.
- Open the flyout and Spread. Closed entries must remain gray and non-activating via mouse, Enter, and Open only. The row Remove button and Edit members still allow cleanup.
- Reopen the application, minimize it to enroll, and add its new window if desired. The old entry stays clearly labeled closed; hovering it must not interact with the reopened window. Explicitly remove the old membership when no longer wanted.
- Restart Stage Manager with a source still running: Not managed is distinct from Application closed; the group header may reconnect a still-valid original window.

## Closed-row removal and all-staged creation

- Keep a group with one closed and one live member. Hover the closed list row without clicking it. Remove must stay on that row while the live preview remains selected, including across periodic updates. Click Remove and verify only the closed membership is removed.
- Repeat with list scrolling, collapse/reopen, and live window-title changes. Right-click removal remains available.
- Stage windows across several apps/groups and park some of them. Press New group: every ready staged window must be listed once, including parked sources outside the current group. App name and title identify each row. Create a subset and confirm parked windows never move and other groups stay intact.
- With no staged windows, New group can still start from visible windows. The menu’s Create from visible windows remains explicitly available.

- Keep the pointer over a closed row through several refreshes and scroll away/back: Remove must remain visibly painted, not just clickable. Repeat with live rows.

- Every fully visible custom-group list row shows Remove even with the pointer outside the list. Verify live and closed rows, scrolling, list collapse, and resizing; removing a row must not open its window.

## Replace closed window

1. Save a group with several windows at distinct positions/sizes (include a maximized one). Close one source; reopen the app and stage its new window.
2. Right-click the group tile. The closed row shows Replace beside Remove without hover; live rows and running Not managed rows do not. Scroll and resize; buttons stay aligned without overlapping the name or each other.
3. Choose Replace on the row. The picker lists staged windows across apps/groups, including parked windows, but excludes other members of the target group. Choose one row with mouse or keyboard, then Replace window.
4. For an active group, the chosen window appears in the saved slot immediately. For an inactive group, it keeps its current state until that group opens. Verify normal and maximized slots retain their layouts.
5. Repeat using the closed preview/name right-click menu → Replace closed window. Both entry points behave identically.
6. Verify the replacement's independent app layout and layouts in other custom groups are unchanged. Restart Stage Manager and reopen the group; the new membership and saved slot persist.
7. Cancel or X-close the picker; the placeholder and membership remain unchanged and the sidebar is usable.
8. With no eligible staged windows, Replace explains how to stage a candidate. If the selected window closes during the picker, report the stale choice without replacing/removing the placeholder.
9. Multiple closed slots from the same app remain independent; replacing one does not automatically fill the others.

## Manual group ordering

1. Start with existing preferences from the previous build. Menu → Group order should show Manual (default). Existing groups retain their saved list sequence instead of moving when activated.
2. In a group menu (⋯ in preview mode, or right-click → Group actions in the flyout), use Move up / Move down. Only that group's list position changes; membership, saved layouts, and active group remain unchanged. First/last boundary actions are disabled.
3. Activate groups in different positions. They stay put, with the same solid marker in preview and icon modes, without an Active name prefix or an outer active outline on preview tiles; moving keyboard focus to another tile must not transfer the active marker.
4. With enough groups to scroll, activate a visible group below the top. Manual mode should preserve the scroll position and avoid an active-first separator/height jump. App tiles remain separated below the group section.
5. Switch to Recently used from Menu → Group order, Custom groups → Group order, or a group's menu. Active-first/recent ordering and its separator return. Reorder actions explain that Manual mode is required.
6. Activate several groups in Recently used mode, then switch back to Manual. The previously arranged manual sequence returns. Recent history continues updating independently.
7. Restart Stage Manager in each mode and verify the selected mode and manual sequence persist. Rename/edit/replace group members without disturbing the sequence. Deleting a group leaves the rest in order; newly created groups append in Manual mode.

## Drag ordering and consistent active markers

1. In Manual mode, drag a custom-group header to a position above/below another group and release at the insertion line. Repeat using the whole custom-group icon in rail mode. Order changes without opening/parking any group or changing membership/layouts.
2. A small click on the same header/icon still opens the group. Clicking an individual miniature preview still opens only that source through the existing gesture flow.
3. Drag first to last, last to first, and to its own position. Cancel with Escape or drop outside the sidebar/group area; order must remain unchanged on cancellation.
4. With many groups, drag near the top/bottom of the viewport and verify automatic scrolling allows access to off-screen destinations. Dragging must not scroll beyond the group section into app-only tiles.
5. Move a group using the menu after dragging, then drag it again. Both paths use the same saved manual sequence. Restart and verify the sequence persists. Recently used mode keeps normal clicks and disables drag reordering; switch back to Manual to recover the chosen order.
6. Current group/app uses an identical accent marker with a black border in preview and icon modes. Names no longer include Active. Moving keyboard focus elsewhere must leave the current marker on its actual group/app.
7. Verify auto-hide stays revealed during dragging, capture is released after drop/cancel, and the sidebar and source windows remain interactive afterwards. Test at 225% scaling and on both docking sides.

## Drag visuals and immediate group info

1. In preview and icon modes, start a group drag. A translucent copy of the visible tile follows the pointer immediately after the drag threshold, while the insertion line still marks the destination. This is a one-time in-memory tile snapshot, not a source-window move or repeated capture.
2. Test scrolling during drag, releasing at a valid destination, dropping outside, Escape, and losing capture. The copy must disappear immediately and no invisible window may block clicks afterwards. Small clicks retain the existing opening action.
3. Hover a custom-group title or icon. Its native bubble should appear without a dwell delay, with a bold full group name and separate availability/action lines. Repeat with long names, closed members, Left/Right docking, and 225% scaling.
4. Move between group names and between Manual/Recently used modes. The actions shown must match the mode; repeated sidebar updates should not reset or flicker the bubble.
5. Begin dragging while the bubble is visible. It hides during the gesture and normal hover resumes afterwards. Verify that the info bubble and drag copy never activate a source window.

- App-group names and icons use the same immediate titled info bubble as custom groups, with app window/shown counts and Open app / overview guidance. App tooltips must not advertise custom-group dragging. Verify preview and rail modes, long app names, and updates as windows are shown/parked.

## Desktop view and marker-only icon tiles

1. Activate a custom group, move/resize some members, then choose Menu → Show desktop. Its managed windows park without removing any membership. No group should retain the current indicator while all are parked.
2. Open the group again. Its latest arrangement returns; other groups and independent app layouts remain unchanged. Repeat from an app tile, an empty active custom group, and with additional individually shown managed windows.
3. A second click while all managed sources are parked returns to the previous group/workspace, not every app. Unmanaged windows remain untouched. Opening another group/app makes the next click show the desktop for the new workspace. Show desktop remains separate from Add all windows.
4. If a source refuses parking, existing transactional rollback and bounded verification keep it recoverable. Test rapid Show desktop → open group during pending checks.
5. In the icon rail, a current group/app uses only the left marker, without an outer square. Keyboard focus uses a small underline so it stays distinguishable from the current marker. Mini-preview behavior stays unchanged.

## Sidebar desktop/return toggle

1. Locate the monitor icon in both modes: beside New group in the icon rail, and on the second header row in preview mode. Resize through narrow and wide widths; it must not overlap Menu, auto-hide, New group, Add all, or status text, and must not add a header row.
2. Activate a custom group, adjust a member, focus a different member, then click the monitor. Windows park with membership/layouts preserved. The icon gains a return arrow and the tooltip/menu reads Return to the group name.
3. Click again while all are parked. The previous group and saved geometry return, with the previous focused member where available. The icon/menu returns to Show desktop. Repeat via the menu to verify both controls share the same action.
4. Repeat with an app group and with individually shown windows from multiple apps outside a custom group. Only the previously shown window set returns for the app workspace; other parked/unmanaged sources stay unchanged.
5. While showing the desktop, close a source, delete/rename a group, or stop managing a member. Closed/recycled identities must not open as a different window. A deleted group is not recreated. Surviving app-workspace windows can still return; unavailable targets explain why no restore is possible.
6. Open a different group/app instead of using Return. The next monitor click must park that new workspace; its following click returns there. Test rapid toggling during parking verification, auto-hide, restart (bookmark intentionally clears), and disabled-state tooltips.
