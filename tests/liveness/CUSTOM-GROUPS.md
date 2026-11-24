# Shared custom groups and saved layouts

Status: implemented; manual testing pending on codex/custom-group-layouts.

## Manual acceptance

1. Start with several ordinary windows (e.g. two Explorer windows and a terminal). Menu → Custom groups → Create group from visible windows. Review selections, name the group Work, and create it. Windows must not move. App tiles remain present. Only eligible on-screen windows on the sidebar monitor are listed.
2. Arrange one shared window differently and create Research, including that window and another app. Click Work, then Research. Each must restore its own placement and size, including snapped/maximized windows. Unmanaged windows stay untouched. Switching groups parks other shown managed windows through the normal switching path.
3. Move/resize Work’s shown windows. Menu → Custom groups → Work → Save current layout. Switch away and back. Work should use the updated layout; Research must retain its original snapshot. Adding an already-present member must not overwrite either snapshot.
4. Click a group preview: only that window opens at the group’s saved placement, leaving other shown windows alone. Header/empty space opens the whole group. Right-click opens its flyout; test the title list, Spread, Open only, and Open group.
5. From a flyout window menu, Add to custom group, then select an existing group. The window must remain in its app tile and other groups. Remove from this group must remove only that membership. Use another group to confirm its copy still works.
6. Stop managing a window from a flyout. It should restore at its latest layout, remain open, and disappear from app tiles and every custom group. Minimize it again: automatic app grouping returns, without recreating removed memberships.
7. Delete a group from Menu → Custom groups → its name. Its windows must remain managed and other groups unchanged. Park group affects only its available members. Close window is separate and sends the application’s ordinary close request (including any unsaved-work prompt).
8. Close a grouped source normally. Its saved entry remains marked Unavailable and must never render/activate a replacement window with a recycled handle. Remove the unavailable membership from the flyout or delete the group. Open group restores only the remaining valid members.
9. Exit Stage Manager normally with grouped windows still running, restart, and click a saved group. Still-existing sources should reconnect safely; already-closed sources remain unavailable. Names and each group’s layout must persist; no programs are relaunched. Rebooted/recreated windows require explicit adding again.
10. Repeat in preview and icon-rail layouts, Left/Right docking, auto-hide, and WGC if desired. Scroll with enough tiles that both group and app copies enter/leave the viewport. No duplicate-position thumbnail glitches or renderers left behind on exit. Test group dialog Apply/Cancel/X and verify sidebar interaction remains available.
11. If multiple monitors are available, create a group spanning monitors and test negative origins/scaling; disconnect a source monitor before restoring to check that the saved window returns to a visible work area.

## Automated coverage

Shared membership/removal, explicit layout updates, independent arrangements, serialization, identity rejection, cross-session recovery identity rebasing, and off-screen placement fallback have model tests. Existing app switching, source recovery, sidebar/flyout, docking, appearance, and picker tests remain enabled. Tests do not manipulate real user windows.
