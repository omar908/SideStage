# SideStage user guide

This guide covers the current Windows app. For installation, start with the
[README](../README.md). Settings apply immediately and save automatically.

## Download and updates

[GitHub releases](https://github.com/omar908/SideStage/releases) provide
a per-user Windows x64 installer and a portable ZIP after a version tag is published.
The executable is console-free and includes the VC++ runtime statically. Exit the
existing app normally before installing, uninstalling, or manually replacing it.

**Menu → Updates** and **Settings → Advanced → Check for updates** open the same
update window. Automatic checks default to On and can be disabled in Advanced;
manual checks remain available. Installation always requires confirmation. The
project's update key authenticates downloads; it is not a Windows publisher
certificate, so Windows warnings can still appear.

See [release/update architecture and maintainer instructions](UPDATES-AND-RELEASES.md)
and [manual update checks](../tests/liveness/UPDATES-AND-RELEASES.md).

## App tiles and spatial overview

See [sidebar layout modes](../tests/liveness/SIDEBAR-LAYOUT-MODES.md) for the layout/readability manual checklist.

Spread windows now provides a scrollable, titled grid and a large selected-window preview. Hover/keyboard selection is passive; clicking a card or the detail preview keeps Open only. The same detail renderer is reused by passive sidebar hover peek. See [Spread browsing and manual checks](../tests/liveness/SPREAD-BROWSING.md).

By default, the sidebar docks left and collects eligible open windows on startup,
then shows the desktop once parking completes. Turn off **Settings → Sidebar →
Collect open windows on launch** to begin without collecting them. Existing preferences
determine docking side and layout. The sidebar reserves work area so maximized
apps fit beside it. **Minimize a window** to
enroll and park it off-screen. Each application gets one compact tile containing
its icon, window count, and a fitted miniature of its windows. Tiles group
**managed windows only**, by executable identity; other app windows stay untouched
until enrolled. Scroll for more apps. Up to 128 managed windows are supported.

- **Click an app header/icon or empty tile space:** restore all its managed windows and focus its last-used member. Switching apps parks the previous shown managed set.
- **Click an individual sidebar preview:** open only that window, leaving other shown windows alone and siblings parked. Hover outlines the visible preview and shows its title in the small top header; it does not raise/reorder previews or activate sources. Overlapping previews target the visible frontmost member; use the overview/list for fully covered windows.
- **Right-click a tile:** open a borderless spatial flyout beside that app tile. Right-click the same tile again to close it; right-click another tile to switch its contents. It fits the monitor work area, uses the other side when needed, and dismisses with Escape or a click outside. The window list, Spread, Open only, and Open app remain available.
- **Hover a preview:** highlight/select it and bring that preview forward inside
  the overview only. The real window stays in place and does not gain focus.
- **Click a preview / Open only:** restore just that window. **Open app** restores all app members and focuses the selected window.
- **Spread windows:** browse stable, scrollable cards with titles and a large selected-window preview. Hover or keyboard navigation selects without activation; clicking a card or detail preview opens only that member. Actual layout restores the spatial map and prior list preference. Neither view changes real positions, sizes, or membership.
- **Open only this window:** restore/focus just the selected member, leaving other
  currently visible windows alone and other parked members parked. It stays part
  of the app tile; this is not permanent detachment. Hover to select then use the
  button, or right-click a window preview for the same action.
- **Right-click a window preview:** Park this window, Add to custom group, Stop managing (restore window), or Close window. Stop managing removes all custom memberships; it does not close the application.

Minimize remains per-window. Tile labels distinguish partially shown apps. The
small **Menu** contains **Pause/Resume**, **Restore all and stop**, **Diagnostics**, and **Restore all and exit**. Right-click blank sidebar space for the same menu. Pause
controls minimize enrollment. Stop restores latest layouts, clears the managed
set, pauses enrollment, and releases reserved space. Close/normal exit restores
latest layouts too; crash/watchdog recovery uses original journaled placement.
Ctrl+Alt+F11 raises the sidebar; Ctrl+Alt+F12 follows Stop. Closing/Escape in the
overview hides it and releases its preview renderers without stopping management.

Manual Add and park, Refresh windows, backend/placement experiments, metrics, and
monitor selection are now in **Diagnostics**. Both sidebar and overview use the
selected backend; WGC remains experimental. Custom groups are an optional layer above automatic app grouping; the earlier layout-comparison controls remain hidden. The earlier view-only app sections are superseded by explicit
click-to-restore-app behavior.

The overview includes a stable, scrollable window-title list beside the desktop (below it in narrow windows). Hover a name to highlight it and bring its matching preview forward inside the flyout without activating the real window or taking keyboard focus. Click confirms opening only that window, matching a preview click. Arrow keys select/highlight without activation; Enter opens only the selected window. **Hide list / Show list** replaces the redundant Close button; Escape and click-outside still dismiss. Hiding the list expands the preview into its space, and this choice is saved across runs. The selected window title appears below the overview. The scrollable list is retained for fully overlapping or similar-looking windows; its rows use explicit alpha-correct text rendering on the translucent flyout. Right-click list rows for the same per-window actions as previews.

The spatial map uses saved on-screen bounds, never parked coordinates. Multiple
monitor outlines and negative origins are supported by the geometry model;
physical multi-monitor/DPI validation is pending. Last-used/hovered previews are
shown in front; this is not an exact Windows z-order reconstruction. Preview
liveness stays source-dependent. Missing/protected or stale images must not be
interpreted as source-window loss. Opening the overview does not force rendering.

Only eligible normal titled top-level windows enroll; desktop, taskbars, owned,
tool, no-activate, cloaked, and this prototype's own windows are excluded. New
minimize events enroll; existing minimized windows are not collected at startup.
Minimize All/Show Desktop can generate eligible events. If the sidebar itself is
minimized, enrollment pauses and the reserved strip is released; Resume docks it
again. Source restoration can briefly show a window without activation while its
geometry settles. First-minimize readiness and full-size parking remain in use.

[Manual app-tile/overview checks](../tests/liveness/APP-SPATIAL.md).

For recognizable, changing source windows, run this in another terminal:

```powershell
.\target\release\SideStage.exe --demo
```

It creates four independent test windows with counters/progress bars. Refresh
the panel's source list and add these windows. Close them when finished.

## Custom groups with saved layouts

Use the top **New group (+)** button (stacked windows with a plus at compact widths) to choose from all staged windows across apps and custom groups, including parked windows and other monitors. Rows include the app name and window title. If nothing is staged yet, it starts with visible windows. **Menu → Custom groups → Create group from visible windows…** remains a separate way to start from the sidebar monitor. Name the group and capture its arrangement without moving any window. You can also explicitly choose Create group from all staged windows in the menu. Groups appear above app tiles and use their own shared stacked-window glyph in preview and icon-rail layouts. The rail keeps New group on its own header row so existing controls remain accessible. Minimizing continues to enroll into app grouping automatically.

A window can belong to several groups, each with an independent saved layout. Moving/resizing windows in the active custom group is saved automatically when switching via another group/app header, and on normal Stop/exit. Other groups retain their own arrangements. Click a group header or empty tile space to restore the group’s available windows at that layout. When no custom group is active, clicking an individual preview opens only that member. With a custom group active, clicking an individual preview from any app or group adds/opens that window in the active group, preserving its other memberships and leaving the other shown windows alone. Header/icon clicks still switch the whole app/group. Right-click for the same spatial overview, window list, and Spread browsing used by app tiles.

Use the visible **⋯** beside a group title (also available in the icon rail), or **Group actions…** in its flyout, for Open group, Park group, Save current layout, Edit members, Rename, and Delete. **Edit members…** opens a checkbox list: current members are checked; managed windows and eligible visible windows can be added. Uncheck a row to remove only that membership. Cancel leaves membership unchanged; saving an empty selection keeps an empty group. Menu → Custom groups → [name] remains available. Adding a member already in a group leaves its saved layout unchanged. Save current layout updates only currently shown, valid members; parked or unavailable members keep their saved placement.

In the flyout, every visible window row has a **Remove** button to remove only that membership. Closed rows also show **Replace…**; the same **Replace closed window…** action is available by right-click. Select one staged window to inherit that slot’s saved position, size, and maximized state. Windows already in the group are excluded. Replacement changes only this group and never launches an app. An active group shows the replacement immediately; an inactive group applies its layout when opened. Right-click a window to **Remove from this group (keep managed)**, **Add to custom group**, **Stop managing (restore window)**, or explicitly **Close window**. Deleting a group keeps its windows managed in their app tiles. Stopping management removes the window from every group; minimizing it again enrolls it normally into its app tile.

Minimizing a member removes it from the custom group active at the time of the minimize, and parks it under its app; its other custom memberships remain. Minimizing an unrelated/new window still enrolls it into app grouping only. An emptied group can remain active for building a new arrangement. Explicit Park group keeps membership unchanged.

**Manual is the default group order**, including when loading older preferences. Drag a custom group’s header or icon to reorder it, or use its menu (⋯ or flyout Group actions) → **Move up / Move down**. Dragging shows a translucent snapshot of the tile following the pointer plus an insertion line, scrolls near the viewport edges, and commits on release; Escape or dropping outside the group area cancels. Preview clicks keep their individual-window action; new groups append at the end. Opening a group keeps its position and scroll offset. The current group has the same solid active marker in preview and icon modes, without adding Active to its name. Preview and icon tiles use the left marker without an outer active outline; keyboard focus in the icon rail is shown by a small underline. The marker remains distinct from keyboard focus. **Menu → Group order → Recently used** enables active-first/recent ordering with a separator below the active group. Switching back to Manual restores the saved manual order. Hovering a custom-group or app-group name/icon immediately shows the same native info bubble with the full name, window counts, and concise actions; it is suppressed during dragging. Another separator distinguishes app tiles. App tiles keep an independent saved placement: arranging a custom group does not change the app tile’s geometry or the placement restored by its header.

Names, membership, ordering mode, manual order, recent history, app placements, and group layouts persist in preferences. Existing windows can reconnect after restarting SideStage using a window-lifetime marker plus process identity; closed/replaced windows keep their saved position as dimmed **Application closed** placeholders and are never relaunched or substituted. Hover, preview clicks, Enter, and Open only cannot activate these entries. Existing-but-unmanaged sources are labeled **Not managed** until opening the group safely reconnects them. Reopened applications are distinct windows; use Replace to explicitly reconnect a closed slot while preserving its layout, or Edit members to add a window with its current layout. A fully off-screen saved placement is moved to an available monitor when restored. Crash/watchdog recovery still uses the original recovery journal.

See [custom group manual checks](../tests/liveness/CUSTOM-GROUPS.md).

Managed snapped layouts retain their proportions when the sidebar changes the available desktop area. Visible windows reflow without activation; parked windows and saved group layouts resolve when opened. Native snap recognition uses the separate restore rectangle and anchored visible bounds, including invisible frame margins. Freely positioned windows keep their chosen size. User moves out of a snap clear the relative layout; original crash/watchdog recovery geometry is unchanged. See [layout recalculation checks](../tests/liveness/LAYOUT-REFLOW.md).

## Excluded apps

Right-click a window inside its flyout and choose **Exclude this app…** to restore
all its managed windows and prevent future enrollment. The app stays open. Saved
custom-group slots remain as disabled **App excluded** placeholders with their layouts.

**Settings → Advanced → Excluded apps…** lists user rules by app name and executable
path. Select one or more and choose **Allow selected apps** to remove those rules;
windows remain where they are until a subsequent interaction enrolls them. Rules
persist across restarts and apply to focus, minimize, Add all, launch collection,
and manual/group enrollment. Built-in Windows exclusions stay protected.

Rules match the same executable path used for app grouping. Browser profiles sharing
that executable are excluded together; other installed copies are independent.
An app update that changes its executable path may require excluding the new path.

**Park this window (keep managed)** only moves it off-screen and keeps memberships.
**Stop managing this window** restores it and removes its memberships, but permits
future enrollment. **Remove from this group** affects only that membership.
**Close window** asks the actual app to close. See [manual checks](../tests/liveness/APP-EXCLUSIONS.md).

## Windows startup

**Settings → Sidebar → Start with Windows** is off by default. SideStage also
appears in **Task Manager → Startup apps**, where you can enable or disable it.
The installer registers its installed path; portable users should keep their
executable in a permanent folder before enabling startup. Settings reads Windows'
actual enabled/disabled state when opened.

**Collect open windows on launch** is separate: it defaults On and collects eligible
windows whenever SideStage launches, then shows the desktop. Turning it off does
not change Windows sign-in startup. Existing preferences and saved groups remain
in their original data folder during the rename.

## Finding and stopping the shell panel

The top toolbar places **Menu** on the left and **Add all windows** on the right. Both layouts use the same larger three-line Menu icon, with a Menu tooltip. In the icon rail, **+ All** sits beneath the Menu and auto-hide buttons and uses the same action. Narrow preview widths also show **+ All** in place of the app/window count line, keeping the header height and first preview position unchanged. Enabled controls use white text with a black outline; disabled Add all actions dim the text and outline and explain availability in a tooltip. The header has no blurred backing (Windows contrast themes retain their palette). Add all windows invokes the native Windows Show desktop action only when the manager is empty, enrollment is active, no minimize events are pending, and eligible non-minimized windows exist. It disables immediately to block rapid repeats before enrollment arrives, and stays disabled while any window is managed. It never offers a reverse/restore-all toggle; use app tiles or individual previews to restore. If the Shell succeeds but no window is enrolled, Pause/Resume explicitly rearms the request after checking the desktop.

If Windows Explorer recreates the taskbar or the desktop reservation is lost, SideStage re-registers its appbar automatically. A bounded check runs every five seconds while docking is active, outside resizing/full-screen apps. **Menu → Repair sidebar docking** forces the same repair without changing group membership or source layouts. Recovery-guard intervention still requires restarting SideStage.

Use **Menu → Settings → Sidebar → Docking side** for Left (default) or Right, and **Menu → Settings → Sidebar → Reveal target** for Visible line only (1 physical pixel), Narrow (1.5 logical pixels, default), Standard (3), Wide (6), or Custom (0.5–32). Options are saved across runs and test-build folders. Right docking mirrors the resize edge, hint line and auto-hide arrow; flyouts open into the desktop. See [docking options and manual checks](../tests/liveness/DOCKING-OPTIONS.md).

The sidebar is a topmost appbar/tool panel: no title bar, minimize/maximize/close buttons, taskbar button, or Alt+Tab entry. Preview tiles default to 260 DIP on first run; resize the edge facing the desktop to change width and thumbnail row height. Drag down to 100 DIP to collapse into the icon rail (snaps to 72 DIP on release), or drag the rail wider to 108 DIP to return to previews. Menu → Settings → Sidebar → Sidebar layout also switches layouts and restores the previous preview width. Click the sidebar-and-arrow icon or use **Menu → Auto-hide** to toggle edge reveal. The icon has an active outline when enabled, and its tooltip names the action. Its arrow shows the next click: toward the docked edge enables auto-hide; toward the desktop disables it. Resizing stops at the normal rail width and never enables auto-hide. Auto-hide deliberately reserves the configured hover target as real desktop space (1.5 logical pixels by default, rounded to physical pixels). Maximized windows leave this strip clear; wider presets expose more desktop and can therefore look more noticeable. This reserved-strip behavior is accepted. The hidden window remains one physical pixel wide and draws the same faint line for every preset; a separate bounds check detects hover across the reserved target on either side: hover anywhere in the reserved strip to open the panel as an overlay, and leave it for about 650 ms to hide. The strip reservation stays the same while the panel reveals/hides, so the work area does not repeatedly resize. Menus, flyouts and resizing hold it open. Turn Auto-hide off in Menu to restore normal docking; selecting a layout preserves the auto-hide preference. **Ctrl+Alt+F11** can reveal it. The reserved work area follows either layout. Layout choice and the last preview width are saved across runs. The spatial overview is an anchored borderless flyout without a taskbar/Alt+Tab entry; Diagnostics remains an ordinary modeless window. The flyout follows a visible tile during layout changes and dismisses if its tile scrolls out of view.

- **Menu / right-click blank space**: Pause/Resume, Layout, Auto-hide, Add all windows, Diagnostics, Restore all and stop, or Restore all and exit.
- **Ctrl+Alt+F11**: show/restore and focus the panel without restoring its sources.
- **Ctrl+Alt+F12**: restore managed windows, stop enrollment, and release the reserved strip.
- **Menu → Restore all and exit**: preserve latest layouts and exit normally. Watchdog/journal recovery remains unchanged.

If Ctrl+Alt+F11 is already registered elsewhere, Diagnostics/console reports the conflict; the always-visible menu and emergency restore shortcut remain the available controls. The historical automation-window feature is a compatibility no-op. Windows startup registration is optional and initially disabled; no tray icon or background service is added.

## Hover peek

Hover an individual sidebar window preview for about 500 ms to inspect a larger, non-activating preview. Leaving the original mini-preview dismisses it immediately. The enlarged peek does not accept input; click the original mini-preview to open only that window. Escape also dismisses. App headers and icon rail icons do not open a peek or full flyout on hover. Use **Menu → Hover peek** to disable/enable it; the choice is saved. See [hover peek and manual checks](../tests/liveness/HOVER-PEEK.md).

## Panel background

The sidebar now draws its default soft fill and border consistently with auto-hide on or off. Use **Menu → Settings → Appearance → Panel background** to open a visual color editor with **Current/New** comparison, a **draggable color marker**, **saturation and opacity sliders**, optional **HEX** entry, a screen **eyedropper**, and up to **12 saved color/opacity swatches**, or reset to **Default soft look**. Background opacity does not fade previews or text. These choices save with other preferences. See [panel appearance checks](../tests/liveness/PANEL-BACKGROUND.md).

## Saved preferences

The last preview width, preview/icon layout, docking side, auto-hide setting, hover target, hover peek setting, custom background color/opacity, selected monitor, preview backend and flyout list visibility are stored in %LOCALAPPDATA%\StageManagerPrototype\preferences.json. Changes save automatically; the file is independent of executable folders and recovery.json. Older builds did not save these choices, so set them once in this build. Width is stored in logical units and fitted to the available monitor; a missing monitor falls back to an available one. Spread still opens through its existing button rather than changing the default spatial overview. See [preference checks](../tests/liveness/PREFERENCES.md).

## Native appearance

The sidebar uses a clear, unblurred background with small GPU-composited blurred backings behind sidebar titles/actions and a subtle full-surface blur on the flyout. Source previews, text, selected rows, and small icon badges remain opaque. It replaces the full-window Acrylic preset so the app does not intentionally change its background on focus loss. Clear-background behavior, inactive consistency, and DWM previews have passed manual acceptance. The flyout blur behind names and footer has also passed manual testing.

The flyout uses a disabled, non-activating blur peer immediately behind its clear foreground window so native child controls cannot cut holes in the blur. The peer follows and hides with the flyout, shares its sidebar owner, and never owns input or source previews.

The clear foreground surface retains normal HWND hit testing and the existing DWM thumbnail destination. It uses neither whole-window opacity nor layered/click-through window styles. Empty tile space still opens the app; a preview opens only its member. Local blur samples the host backdrop in the compositor; there is no new screenshot/readback loop or capture timer. Backing rectangles and visual objects are reused when unchanged.

High contrast, Windows transparency off, energy saver, remote sessions, or unavailable alpha composition use a solid fallback. If local blur alone is unavailable, the background remains clear with tinted readability backings. **Menu → Diagnostics** reports the appearance path. Light/dark still controls text and local backing colors; it does not intentionally depend on foreground focus.

The prototype uses documented [DWM alpha compositing](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmenableblurbehindwindow) and [host backdrop brushes](https://learn.microsoft.com/en-us/uwp/api/windows.ui.composition.compositor.createhostbackdropbrush) with a small Gaussian effect. The legacy DWM call is used for alpha support, not as a modern blur implementation. See [clear-background manual checks](../tests/liveness/CLEAR-BACKGROUND.md).

## Stable tiles and overlay footprint settings

Preview tiles reserve a consistent scrollbar gutter, so crossing the scrollable/non-scrollable threshold no longer changes their width or height. The unused gutter remains clear when scrolling is unnecessary; icon-rail sizing is unchanged. Resizing the panel still deliberately changes preview sizes.

Menu → Settings → Previews contains independent Hover preview and Window overview percentages. Both default to 100%, preserving the existing 760×520 and 900×640 logical-pixel targets respectively. Presets and a validated custom whole percentage support 50–200%; 100% is the per-setting reset. The percentage scales preferred width and height before Windows DPI scaling and monitor-bound fitting. It is not a percentage of monitor resolution or preview area. Larger choices can reach the available monitor limits and therefore look identical on small/high-scaling displays. Source aspect ratio remains preserved by the existing renderer. Both values autosave and older preferences load at 100%. The hover delay and noninteractive behavior remain unchanged. See [footprint checks](../tests/liveness/PREVIEW-FOOTPRINTS.md).


## Native Settings and shared actions

Menu → Settings opens one modeless, resizable native window; repeated opens bring it forward. Closing/minimizing Settings does not stop SideStage. Sidebar, Previews, Appearance, Groups, and Advanced categories organize the existing preferences. A category dropdown replaces the left list at narrow widths, the content scrolls independently, and keyboard focus reveals off-screen rows. Settings has an ordinary taskbar/Alt+Tab entry; the sidebar retains its shell-panel behavior.

Valid changes apply and save immediately. Numbers save on Enter or leaving the field, including when closing Settings. Each preference shows its default, a Modified indicator when appropriate, and a per-setting Reset. Invalid edits stay inline without changing saved values. Save failures expose Retry; retries set an absolute value rather than toggling again. Save-only retries do not clear an unrelated native apply failure. Background editing reuses the existing color/opacity/swatches picker. Settings and sidebar controls use the same typed actions, and state changes made through either path stay synchronized. Reset affects preferences only, preserving managed windows, groups and recovery records.

The short sidebar menu keeps common window/group actions, auto-hide, Settings, Diagnostics, and restore/exit. Advanced Settings includes preview backend, monitor selection and docking repair.
