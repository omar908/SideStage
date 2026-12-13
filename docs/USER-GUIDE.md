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

Manual Add and park, Refresh windows, placement experiments, metrics, and monitor
selection are in **Diagnostics**. Sidebar previews and the overview use DWM.
Custom groups are an optional layer above automatic app grouping; earlier view-only
app sections are superseded by explicit click-to-restore-app behavior.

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

## Taskbar and Alt+Tab group routing

Selecting an already managed window through the taskbar or Alt+Tab keeps the current
app/custom group if it contains that window. Otherwise SideStage opens the most
recently used group containing it, focuses that window, and restores the group's
layout. With no matching history, it uses the window's app group.

Specific-window membership matches the actual window lifetime, not its title or
another window from the same app. All-windows membership matches the app rule.
Routing rechecks membership, so removed slots and deleted groups cannot claim a window.
History lasts for this run only, does not reorder the sidebar, and clears on Restore
all/stop. Explicit sidebar clicks retain their current actions. New-window enrollment,
app exclusions, paused tracking, and recovery safeguards remain in effect.

## Custom groups with saved layouts

Use **New group (+)** or the Custom groups menu to open the shared membership editor.
Select an app on the left, then choose its membership on the right:

- **All windows** keeps an app rule, including currently open eligible windows and
  windows enrolled later. Closing every window leaves a **Not running** app slot.
  SideStage does not launch closed apps. Opening the group discovers eligible open
  windows; opening its flyout remains passive.
- **Specific windows** saves only the checked windows and their placements. Switching
  from All windows freezes the current selection. Existing saved groups keep this mode.

A group can mix both modes, such as all VS Code windows and only Downloads from Explorer.
The editor lists staged windows and other eligible open windows. Creating from visible
windows preselects those on the sidebar monitor; creating from staged windows preselects
staged sources. Name and save without moving the sources. **Flyout top-right → Edit members…** or **Group ⋯ → Edit members…**
opens the same editor. Cancel changes nothing; an edited group may be left empty.
Rename directly in **Edit members** and Save to apply the name and membership
changes together. **Group ⋯ → Rename group…** (also available under the flyout’s
**Group actions**) remains available for a name-only change. Cancel leaves both unchanged.
A **Not running** All-windows row waits for that app to reopen; it is not an
individual saved slot and has no Replace action.

A window can belong to multiple groups, with independent saved layouts. Changes to the
active custom group are saved when switching away or exiting normally. Existing window
layouts are retained when converting to an app rule. A newly observed window starts at
its current placement; closed windows are never matched to new ones by title or order.

Click a group header/icon to open its available members. An app rule can collect eligible
open windows even when they were not staged yet. Excluded apps remain excluded. New
matching windows join app rules through normal enrollment without stealing focus.

With a custom group active, clicking a window preview joins/opens it in that group;
headers switch the whole group/app. Minimizing a **specific-window** member removes
that membership. Minimizing an **All windows** member parks it and keeps the app rule.

The flyout and Spread share the existing previews and per-window Open only behavior.
Exact-window rows have **Remove** and closed placeholders have **Replace…**. App-rule
rows have **App ×**, and their context menu says **Remove app from this group**: this
removes that entire app rule and its cached layouts from this group, keeping windows
managed elsewhere. Use Edit members to switch to Specific windows for a subset.

**Stop managing this window** restores it and permits future enrollment; an app rule
can include it again. **Exclude this app…** prevents enrollment globally while retaining
saved memberships. **Close window** asks the source app to close. Deleting a group keeps
its windows managed in their app tiles and other groups.

Groups retain manual ordering, drag reordering, full-title tooltips, and independent
layouts. Exact closed-window slots still require explicit replacement. Rules match the
same application identity as app grouping. Packaged apps use package family plus relative executable, so package updates remain matched. Ordinary desktop apps use their full executable path; copies installed elsewhere are separate.

See [mixed-membership manual checks](../tests/liveness/GROUP-APP-MEMBERSHIP.md).

## Excluded apps

Right-click a window inside its flyout and choose **Exclude this app…** to restore
all its managed windows and prevent future enrollment. The app stays open. Saved
custom-group slots remain as disabled **App excluded** placeholders with their layouts.

**Settings → Advanced → Excluded apps…** lists user rules by app name and application
identifier (a package key or executable path). Select one or more and choose **Allow selected apps** to remove those rules;
windows remain where they are until a subsequent interaction enrolls them. Rules
persist across restarts and apply to focus, minimize, Add all, launch collection,
and manual/group enrollment. Built-in Windows exclusions stay protected.

Rules match the same application identity used for app grouping. Packaged app updates retain exclusions through their Windows package family and relative executable. Browser profiles sharing an executable are excluded together. Ordinary desktop apps still match their full executable path, so a changed installation path may require a new exclusion.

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

The last preview width, preview/icon layout, docking side, auto-hide setting, hover target, hover peek setting, custom background color/opacity, selected monitor and flyout list visibility are stored in %LOCALAPPDATA%\StageManagerPrototype\preferences.json. Changes save automatically; the file is independent of executable folders and recovery.json. Older builds did not save these choices, so set them once in this build. Width is stored in logical units and fitted to the available monitor; a missing monitor falls back to an available one. Spread still opens through its existing button rather than changing the default spatial overview. See [preference checks](../tests/liveness/PREFERENCES.md).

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

The short sidebar menu keeps common window/group actions, auto-hide, Settings, Diagnostics, and restore/exit. Advanced Settings includes monitor selection and docking repair.

## Apps that close to the tray

An app can hide its window without ending its process. SideStage stops managing
that hidden window rather than showing it again from a cached preview. Saved custom
group layouts remain; reopen the window from the app or its tray icon to make it
eligible again. Normal SideStage exit keeps app-hidden windows hidden. Crash recovery
continues to use its original recovery placements.

## Lower-overhead layout

Choose **Settings → Sidebar → Icon rail** to hide sidebar mini-previews, and disable
**Hover peek** to avoid previews on hover. Opening a group overview still shows DWM
previews on demand. Integrated graphics can provide Windows desktop composition; a
dedicated GPU is not required by SideStage. Responsiveness on low-end CPUs/GPUs still
needs testing on the actual machine; the desktop benchmark is not a Celeron guarantee.

Old saved WGC preferences automatically use DWM without resetting other settings.
The obsolete backend field disappears on the next settings write.

### Packaged app updates

Windows-packaged apps use their package family and executable path within the package, independent of version, architecture, or installation drive. Existing saved WindowsApps paths migrate automatically when preferences load and are persisted on the next changed settings save. Duplicate rules for older/newer versions collapse into one rule. Different publishers and executables remain separate.

**All windows** rules and exclusions survive these updates. **Specific windows** still refer to the exact window lifetime: reopening an app does not silently replace a closed slot. Use **Replace closed window**, or choose **All windows** for future windows. Saved placement, titles, ordering, and recovery data are preserved.

## Fullscreen pause (optional)

Settings > Sidebar > **Pause while a fullscreen app is active** is on by default. Explicitly saved On/Off choices are preserved; Reset returns to On. When enabled, a foreground fullscreen app on the sidebar monitor temporarily hides the panel, flyout, and peek and releases reserved desktop space. Automatic enrollment and group switching pause. Groups, parked windows, and user preferences remain intact; the recovery guard continues running.

Leaving fullscreen or focusing another app restores normal docking without activating a group or enabling manually paused enrollment. Maximized windows stay unaffected. Borderless fullscreen is detected by full monitor bounds, not the smaller desktop work area. Games vary, so test your games before relying on this behavior. See [manual checks](../tests/liveness/FULLSCREEN-PAUSE.md).

Fullscreen pause also releases DWM preview registrations and disposes preview overlay windows. They are recreated when normal use resumes. Saved groups/layouts remain resident, as do fullscreen detection and the recovery guard; the process does not drop to zero CPU or memory usage.

## Preference backups and recovery

SideStage stores immutable snapshots in `%LOCALAPPDATA%\StageManagerPrototype\preferences.backups` before migrating app identities and before replacing changed settings. Unreadable files are also copied when possible. Snapshots retain the original bytes, including groups, layouts, and unknown fields. Each category (`migration`, `previous`, `unreadable`) retains eight distinct snapshots; routine saves do not rotate migration snapshots. These local copies contain the same window-title and application metadata as your preferences.

If preferences cannot be read or validated, SideStage uses temporary defaults with saving disabled. It preserves the existing file and shows an error; correct or restore `preferences.json`, then restart SideStage. Backup failures block migration/replacement. Changes made by another version or an external editor after loading also block replacement until restart.

To restore a known good snapshot, exit SideStage, preserve the current preferences file, then copy the chosen snapshot to `preferences.json` and restart a current version. Saved exact-window slots can remain closed placeholders. Preference recovery does not modify `recovery.json`. Older SideStage releases do not gain these safeguards; avoid reopening older binaries against newer settings.
