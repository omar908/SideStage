# SideStage

A lightweight native Rust window manager for Windows 10/11, inspired by macOS Stage Manager, with app tiles, custom groups,
live previews where source applications support them, and recoverable off-screen
window parking. It uses Win32, GDI, and DWM directly without a WebView.

SideStage is an early release. Version 0.1.1 has been published with SideStage branding, and updating from v0.1.0 has been manually verified. See the [current status and release checklist](docs/RELEASE-READINESS.md)
for implemented behavior, known limitations, and outstanding validation.

## Download and updates

[GitHub releases](https://github.com/omar908/stage-manager-prototype/releases) provide
a per-user Windows x64 installer and a portable ZIP after a version tag is published.
The executable is console-free and includes the VC++ runtime statically. Exit the
existing app normally before installing, uninstalling, or manually replacing it.

**Menu → Updates** and **Settings → Advanced → Check for updates** open the same
update window. Automatic checks default to On and can be disabled in Advanced;
manual checks remain available. Installation always requires confirmation. The
project's update key authenticates downloads; it is not a Windows publisher
certificate, so Windows warnings can still appear.

See [release/update architecture and maintainer instructions](docs/UPDATES-AND-RELEASES.md)
and [manual update checks](tests/liveness/UPDATES-AND-RELEASES.md).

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
**Close window** asks the actual app to close. See [manual checks](tests/liveness/APP-EXCLUSIONS.md).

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

## Build from source

Requires Rust stable and the Windows MSVC build tools. No administrator rights,
WebView, or Node.js is required. Start with Windows is optional and off by default. Optional HTTPS requests check/download
GitHub releases; no window titles, layouts, or preferences are uploaded.

```powershell
cargo build --release --locked
.\target\release\SideStage.exe
```

Normal executable launches open the sidebar without a console window. Startup
errors appear in a dialog. Explicit diagnostic commands attach to the launching
terminal when one exists; they never create a new console. In PowerShell, use a
pipeline when you need to wait for a GUI-subsystem command and capture output:

```powershell
.\target\release\SideStage.exe --help | Out-Host
.\target\release\SideStage.exe --smoke-test | Out-Host
```

The recovery guard and test workers stay noninteractive. Do not run recovery or
smoke tests alongside a running sidebar.

## Native appearance

The sidebar uses a clear, unblurred background with small GPU-composited blurred backings behind sidebar titles/actions and a subtle full-surface blur on the flyout. Source previews, text, selected rows, and small icon badges remain opaque. It replaces the full-window Acrylic preset so the app does not intentionally change its background on focus loss. Clear-background behavior, inactive consistency, and DWM previews have passed manual acceptance. The flyout blur behind names and footer has also passed manual testing.

The flyout uses a disabled, non-activating blur peer immediately behind its clear foreground window so native child controls cannot cut holes in the blur. The peer follows and hides with the flyout, shares its sidebar owner, and never owns input or source previews.

The clear foreground surface retains normal HWND hit testing and the existing DWM thumbnail destination. It uses neither whole-window opacity nor layered/click-through window styles. Empty tile space still opens the app; a preview opens only its member. Local blur samples the host backdrop in the compositor; there is no new screenshot/readback loop or capture timer. Backing rectangles and visual objects are reused when unchanged.

High contrast, Windows transparency off, energy saver, remote sessions, or unavailable alpha composition use a solid fallback. If local blur alone is unavailable, the background remains clear with tinted readability backings. **Menu → Diagnostics** reports the appearance path. Light/dark still controls text and local backing colors; it does not intentionally depend on foreground focus.

The prototype uses documented [DWM alpha compositing](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmenableblurbehindwindow) and [host backdrop brushes](https://learn.microsoft.com/en-us/uwp/api/windows.ui.composition.compositor.createhostbackdropbrush) with a small Gaussian effect. The legacy DWM call is used for alpha support, not as a modern blur implementation. See [clear-background manual checks](tests/liveness/CLEAR-BACKGROUND.md).

## App tiles and spatial overview

See [sidebar layout modes](tests/liveness/SIDEBAR-LAYOUT-MODES.md) for the new layout/readability manual checklist.

Spread windows now provides a scrollable, titled grid and a large selected-window preview. Hover/keyboard selection is passive; clicking a card or the detail preview keeps Open only. The same detail renderer is reused by passive sidebar hover peek. See [Spread browsing and manual checks](tests/liveness/SPREAD-BROWSING.md).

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

[Manual app-tile/overview checks](tests/liveness/APP-SPATIAL.md).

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

See [custom group manual checks](tests/liveness/CUSTOM-GROUPS.md).

Managed snapped layouts retain their proportions when the sidebar changes the available desktop area. Visible windows reflow without activation; parked windows and saved group layouts resolve when opened. Native snap recognition uses the separate restore rectangle and anchored visible bounds, including invisible frame margins. Freely positioned windows keep their chosen size. User moves out of a snap clear the relative layout; original crash/watchdog recovery geometry is unchanged. See [layout recalculation checks](tests/liveness/LAYOUT-REFLOW.md).

## Hover peek

Hover an individual sidebar window preview for about 500 ms to inspect a larger, non-activating preview. Leaving the original mini-preview dismisses it immediately. The enlarged peek does not accept input; click the original mini-preview to open only that window. Escape also dismisses. App headers and icon rail icons do not open a peek or full flyout on hover. Use **Menu → Hover peek** to disable/enable it; the choice is saved. See [hover peek and manual checks](tests/liveness/HOVER-PEEK.md).

## Panel background

The sidebar now draws its default soft fill and border consistently with auto-hide on or off. Use **Menu → Settings → Appearance → Panel background** to open a visual color editor with **Current/New** comparison, a **draggable color marker**, **saturation and opacity sliders**, optional **HEX** entry, a screen **eyedropper**, and up to **12 saved color/opacity swatches**, or reset to **Default soft look**. Background opacity does not fade previews or text. These choices save with other preferences. See [panel appearance checks](tests/liveness/PANEL-BACKGROUND.md).

## Saved preferences

The last preview width, preview/icon layout, docking side, auto-hide setting, hover target, hover peek setting, custom background color/opacity, selected monitor, preview backend and flyout list visibility are stored in %LOCALAPPDATA%\StageManagerPrototype\preferences.json. Changes save automatically; the file is independent of executable folders and recovery.json. Older builds did not save these choices, so set them once in this build. Width is stored in logical units and fitted to the available monitor; a missing monitor falls back to an available one. Spread still opens through its existing button rather than changing the default spatial overview. See [preference checks](tests/liveness/PREFERENCES.md).

## Finding and stopping the shell panel

The top toolbar places **Menu** on the left and **Add all windows** on the right. Both layouts use the same larger three-line Menu icon, with a Menu tooltip. In the icon rail, **+ All** sits beneath the Menu and auto-hide buttons and uses the same action. Narrow preview widths also show **+ All** in place of the app/window count line, keeping the header height and first preview position unchanged. Enabled controls use white text with a black outline; disabled Add all actions dim the text and outline and explain availability in a tooltip. The header has no blurred backing (Windows contrast themes retain their palette). Add all windows invokes the native Windows Show desktop action only when the manager is empty, enrollment is active, no minimize events are pending, and eligible non-minimized windows exist. It disables immediately to block rapid repeats before enrollment arrives, and stays disabled while any window is managed. It never offers a reverse/restore-all toggle; use app tiles or individual previews to restore. If the Shell succeeds but no window is enrolled, Pause/Resume explicitly rearms the request after checking the desktop.

If Windows Explorer recreates the taskbar or the desktop reservation is lost, SideStage re-registers its appbar automatically. A bounded check runs every five seconds while docking is active, outside resizing/full-screen apps. **Menu → Repair sidebar docking** forces the same repair without changing group membership or source layouts. Recovery-guard intervention still requires restarting the prototype.

Use **Menu → Settings → Sidebar → Docking side** for Left (default) or Right, and **Menu → Settings → Sidebar → Reveal target** for Visible line only (1 physical pixel), Narrow (1.5 logical pixels, default), Standard (3), Wide (6), or Custom (0.5–32). Options are saved across runs and test-build folders. Right docking mirrors the resize edge, hint line and auto-hide arrow; flyouts open into the desktop. See [docking options and manual checks](tests/liveness/DOCKING-OPTIONS.md).

The sidebar is a topmost appbar/tool panel: no title bar, minimize/maximize/close buttons, taskbar button, or Alt+Tab entry. Preview tiles default to 260 DIP on first run; resize the edge facing the desktop to change width and thumbnail row height. Drag down to 100 DIP to collapse into the icon rail (snaps to 72 DIP on release), or drag the rail wider to 108 DIP to return to previews. Menu → Settings → Sidebar → Sidebar layout also switches layouts and restores the previous preview width. Click the sidebar-and-arrow icon or use **Menu → Auto-hide** to toggle edge reveal. The icon has an active outline when enabled, and its tooltip names the action. Its arrow shows the next click: toward the docked edge enables auto-hide; toward the desktop disables it. Resizing stops at the normal rail width and never enables auto-hide. Auto-hide deliberately reserves the configured hover target as real desktop space (1.5 logical pixels by default, rounded to physical pixels). Maximized windows leave this strip clear; wider presets expose more desktop and can therefore look more noticeable. This reserved-strip behavior is accepted. The hidden window remains one physical pixel wide and draws the same faint line for every preset; a separate bounds check detects hover across the reserved target on either side: hover anywhere in the reserved strip to open the panel as an overlay, and leave it for about 650 ms to hide. The strip reservation stays the same while the panel reveals/hides, so the work area does not repeatedly resize. Menus, flyouts and resizing hold it open. Turn Auto-hide off in Menu to restore normal docking; selecting a layout preserves the auto-hide preference. **Ctrl+Alt+F11** can reveal it. The reserved work area follows either layout. Layout choice and the last preview width are saved across runs. The spatial overview is an anchored borderless flyout without a taskbar/Alt+Tab entry; Diagnostics remains an ordinary modeless window. The flyout follows a visible tile during layout changes and dismisses if its tile scrolls out of view.

- **Menu / right-click blank space**: Pause/Resume, Layout, Auto-hide, Add all windows, Diagnostics, Restore all and stop, or Restore all and exit.
- **Ctrl+Alt+F11**: show/restore and focus the panel without restoring its sources.
- **Ctrl+Alt+F12**: restore managed windows, stop enrollment, and release the reserved strip.
- **Menu → Restore all and exit**: preserve latest layouts and exit normally. Watchdog/journal recovery remains unchanged.

If Ctrl+Alt+F11 is already registered elsewhere, Diagnostics/console reports the conflict; the always-visible menu and emergency restore shortcut remain the available controls. The historical automation-window feature is a compatibility no-op. Windows startup registration is optional and initially disabled; no tray icon or background service is added.

## Working direction

The sidebar prototype uses **DWM with off-screen parking**, keeping
source windows restored. Tested VS Code and standalone terminals continued
updating off-screen and under overlapping windows; tested browsers became stale.
DWM retained the last image in those stale cases, so no separate snapshot cache
is planned for this prototype. Live updates remain application-dependent.
**WGC stays available for experimental comparison.** Sidebar switching is implemented for manual testing; mixed-DPI parking/recovery
and resource validation remain.
See [the latest manual findings](docs/LIVENESS-REPORT.md#additional-manual-findings-and-working-direction).

## Compare preview modes

1. Add a source through Diagnostics, then use the overview Open only action for
   a single-source visible baseline.
2. Select **Move off-screen (experimental)**, then **Apply experiment**.
3. Use **Show original (experiment)** before comparing **Minimize** and **Hide**.
4. Observe whether the counter, video, or download progress still changes.

The point is to establish which apps keep rendering in each state. DWM gives us
live thumbnail relationships, not a guarantee that every application will
continue drawing while hidden, minimized, or occluded. A stale/black preview is
a test finding; it does not mean the source window is lost. Parking normalizes maximized/minimized sources before moving them; final
normal restoration uses their latest working placement/show state; recovery
retains the original baseline. Protected/DRM content and
higher-integrity apps may be unavailable. DWM remains the default backend.

**Remove from sidebar**, **Restore all / stop**, and **Ctrl+Alt+F12** return managed windows.
If the global hotkey is already taken, placement experiments are disabled.
Closing the panel restores windows. Changing display configuration also requests
restoration. The sidebar reserves work area while docked; Windows shortcuts remain available.

## Compare DWM and Windows.Graphics.Capture

The **Preview** dropdown in Diagnostics switches sidebar/overview previews between **DWM** (default) and
**Windows.Graphics.Capture (10 fps)**. Existing sources keep their placement;
switching backends does not restore, minimize, or move them. DWM registration failures retain the previous backend. WGC starts lazily for
visible cards, with capture failures reported in Diagnostics for the selected card rather than silently
falling back.
Removing cards, switching back to DWM, or exiting closes their capture sessions.

WGC needs supported Windows capture APIs (including cursor exclusion, Windows 10
2004 or newer), capture permission, and hardware D3D11. Windows may show a capture
border. The prototype leaves that privacy indicator enabled. Protected content
and elevated apps can reject capture or show blank frames.

This implementation polls a two-buffer free-threaded frame pool at up to 10 fps,
reads GPU frames back to CPU, downsizes them to at most 640×480, and paints them
with GDI. It keeps one CPU image per source and writes no images to disk. Cursor
capture is disabled so pointer motion cannot masquerade as content changes.
WGC sessions are created only for visible cards and are closed when cards scroll
out of view. Counts reset when a session restarts. DWM relationships remain
registered but off-viewport thumbnails are hidden and partial cards are clipped.
DWM has no
capture/repaint timer; WGC intentionally incurs extra work. This is a **liveness
experiment**, not a fair power comparison against a future GPU-only WGC renderer.

Diagnostics shows samples received, samples whose downsized pixels changed,
for the selected WGC card,
and elapsed time since the last sample/change. A rising sample count alone does
not prove useful source content is live; inspect the visible fixture counter too.
Small changes may disappear during downsampling, and animated decorations can
change while the useful content remains stale. No-frame periods preserve the
last image and increase its age. Errors appear in Diagnostics for the selected card; retry by switching
back to DWM and then WGC.

See [the manual comparison checklist](tests/liveness/WGC-COMPARISON.md).

## Recovery foundation

Before changing a source, save its original WINDOWPLACEMENT with an atomic,
flushed journal replacement. Normal removal/stop/exit restores the latest
in-memory working placement and retires the original record only after successful
restoration. Crash/watchdog recovery uses the original on-disk placement. Identify it using its HWND, PID, process creation
time, and a per-session window property, avoiding restoration of a recycled HWND.
No window titles, pixels, or document contents are persisted.

A separate copy of the executable waits on the UI process and a heartbeat event.
It restores journaled windows when the UI process exits or stops responding for
about eight seconds. The UI refuses further placement if the guard intervened or
exited. The guard keeps the single-instance object alive until recovery ends.

The journal lives in `%LOCALAPPDATA%\StageManagerPrototype\recovery.json`.
Startup retries pending restoration. If neither process is running:

```powershell
.\target\release\SideStage.exe --recover
```

This is a recovery mechanism, not an absolute guarantee. Killing both processes,
corrupting the journal, a target app refusing Windows requests, privilege changes,
or system failure remain limitations. Failed restore requests retain journal
entries. Accepted asynchronous placement requests may still depend on the target
app responding. Never rely on a thumbnail as the only way to reach important work.

## Resource measurements

The panel displays aggregate CPU and working-set memory for **app + guard** once
per second. CPU is expressed as a percentage of **one logical core**, not Task
Manager's whole-machine percentage. The first reading includes startup work.
With DWM selected, the normal message loop blocks between events; there is no continuous repaint
loop, automatic window enumeration, or per-frame capture. The 1 Hz heartbeat and
telemetry remain active. Window discovery also responds to focus/minimize events and explicit collection requests.

```powershell
.\target\release\SideStage.exe --idle-benchmark
```

This opens an empty panel for 65 seconds, discards five seconds of CPU warmup,
prints a 60-second CPU measurement, then closes automatically. It does not change any other
windows. No benchmark should be run concurrently with another lab instance.

To register four changing demo sources automatically for a short active check:

```powershell
.\target\release\SideStage.exe --live-benchmark
```

This runs for 20 seconds (five seconds of warmup), closes the panel, and stops
only its own demo-source process. It never moves your existing windows.

These figures exclude Windows DWM and the source apps. Live previews can increase
their GPU/power use even when our process CPU stays low. Compare Task Manager's
CPU/GPU/power readings before and after adding one and four changing sources.
Also compare the demo sources running without the panel, to separate their cost.
See the [release checklist](docs/RELEASE-READINESS.md) for current validation work; the [original experiment plan](docs/PROTOTYPE-PLAN.md) preserves earlier decisions.

## Real-application liveness observations

See [the liveness report](docs/LIVENESS-REPORT.md) and
[reproducible fixture instructions](tests/liveness/README.md). Browser and Explorer
comparisons showed app-dependent off-screen behavior and stale minimized/hidden
previews. Use the backend dropdown for the next capture-backend comparison.

## Validate

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
.\target\release\SideStage.exe --smoke-test
```

The desktop smoke test manipulates **only its own temporary fixture windows**.
It verifies DWM registration, normal-exit restoration, forced-process-exit
restoration for all three modes, and the heartbeat-timeout recovery path. It
checks visibility, original position/size, and journal completion. It does not
prove that thumbnail contents remain live. Requires an interactive Windows
desktop. Fixture journals stay in a printed temporary directory for inspection.

CI checks formatting, lints, unit tests, and release compilation and uploads an
unsigned Windows executable. Interactive DWM smoke tests are manual/local.
Tagged releases build a per-user installer, portable ZIP, and verified update feed. PR CI also validates packaging without signing secrets. Start with Windows is separate from collection and initially disabled.

## Modules

- `model`: serializable recovery records and thumbnail geometry.
- `platform`: Win32 identity, placement, monitor enumeration, and DWM wrappers.
- `recovery`: journal, watchdog, startup recovery, and single-instance lifecycle.
- `sidebar`: transactional stage switching and rollback.
- `groups`: membership, application organization, and row geometry.
- `sections`: native section controls.
- `dialogs`: native grouping menus and reviewed workspace selection.
- `ui/group_actions`: retained custom-group proof-of-concept commands.
- `ui/apps_ui`: app tiles, app activation, and single-window actions.
- `appearance`: Windows palette, clear alpha surface, local backing layout, and fallback policy.
- `paint_alpha`: captured clipping regions, buffered opacity, RGBA initialization, and clipped theme-text composition.
- `backdrop`: isolated Windows compositor runtime and reusable localized blur visuals.
- `spatial_model`: monitor mapping, overlap selection, spread placement, request identity.
- `spatial`: modeless native spatial overview and preview lifecycle.
- `parking`: asynchronous minimize-enrollment readiness and timeout policy.
- `dock`: Shell appbar work-area reservation and cleanup.
- `window_events`: native out-of-context minimize/geometry notification source.
- `tracking`: testable enrollment intent, hook ownership, stale-event filtering, refresh retries, and display-topology policy.
- `ui/tracking_ui`: power/display lifecycle adapter, capture refresh, and docking repair.
- `watchdog` / `system_clock`: testable recovery decisions and Windows awake-only time.
- `geometry`: bounded pre-minimize outer bounds, matched by process identity.
- `capture`: worker-owned WinRT/D3D11 capture and bounded frame cache.
- `preview`: selectable DWM/WGC rendering.
- `ui`: native sidebar orchestration and preview panel, replaceable later.
- `controls`: shared native command identifiers.
- `cards`: owned application icons and per-card native removal controls.
- `diagnostics`: independent modeless lab window with its own DPI/font lifecycle.
- `demo`: changing source windows for manual tests.
- `smoke`: isolated desktop recovery experiments.

MIT licensed. A separate project from Clippy-board; no code or settings in that
application are changed by this prototype.

## Full-size parking

Displayed outer bounds are saved separately from Windows normal restore bounds.
Parking unmaximizes the source as needed but requests its full saved width/height
off-screen; activation can re-maximize it. Normal and snapped/stretched sources
return to their displayed rectangle rather than an older unsnapped restore size.
This preserves geometry, not Windows snap-layout membership or snap-assist state.

Parking reserves 256 logical pixels beyond the leftmost edge of the whole virtual desktop (576 physical pixels at 225% scaling). The target uses the higher of source-window and monitor DPI, including DPI-unaware apps, and retains that clearance if off-screen DPI changes. Settled actual bounds are verified asynchronously after enrollment, app/group switches, and explicit parking. Up to three position-only corrections use the actual final width; checks stop within three seconds and a failed regular park restores the source instead of claiming success. Reopening/removing a source or stopping management cancels its pending checks. See [parking clearance manual checks](tests/liveness/PARKING-CLEARANCE.md).

**Show desktop** is available as a monitor-shaped sidebar button in both preview and icon modes, and in the menu. It parks currently shown managed windows using the normal verified parking action. It saves the current app/custom-group arrangement, clears the current workspace indicator, and preserves membership, manual order, and other groups’ layouts. While everything remains parked, the same button/menu changes to **Return to …** and restores the previous custom group or exact app workspace, including its previous focus when available. Closed/reused windows are skipped safely, and deleted groups are not recreated. Opening another workspace makes the next click show the desktop for that workspace. The return bookmark is session-only; group layouts remain saved as usual. You can also open a group/app tile directly. Unmanaged windows stay untouched; this is separate from Add all windows and does not invoke the Windows Show desktop toggle or minimize-to-remove gesture.

While minimize enrollment is enabled, native foreground, move/size, and top-level
location events retain up to 512 recent eligible on-screen frames. This captures
pre-minimize dimensions that are no longer available from minimized icon bounds.
History contains positions/state and process identity only, no titles or pixels.
Create/destroy notifications clear reused handles; observations are checked against
the journaled process identity before use. Missing history falls back to available
restore geometry. Existing journals without the new frame field remain readable.

Diagnostics shows actual versus saved outer size for the selected source. These
are outer pixels; restored versus maximized chrome/client space can differ. App
constraints or DPI transitions can adjust requested dimensions, so native results
need manual validation. Group behavior is unchanged by this sizing change.

### Sleep and resume tracking

Suspend releases event hooks and freezes pending parking deadlines. Resume refreshes passive previews, repairs docking, and replaces the hook source before accepting new minimize events. Enrollment that was explicitly paused stays paused. Refresh retries are bounded; Diagnostics reports failures and Resume can retry tracking. Consecutive automatic/interactive resume broadcasts do not reset a successfully refreshed source twice.

The recovery guard still detects eight seconds without a heartbeat while Windows is awake; its clock excludes sleep and hibernation. Parent exit, stop, wait failures, clock failures, and genuine freezes retain recovery behavior. A guard intervention stays latched and requires restarting the prototype. Original crash-recovery placements and journal ownership are unchanged. Physical monitor layout changes still restore windows and stop enrollment; work-area-only changes do not. Foreground enrollment and taskbar/Alt+Tab reconciliation use this same lifecycle; see below. See [sleep/resume checks](tests/liveness/SLEEP-RESUME.md).

### Focus enrollment and external activation

With enrollment enabled, focusing an eligible top-level app window enrolls it in place without moving it or parking other windows. Minimize still parks it under its app. Focusing a parked managed window through the taskbar or Alt+Tab uses the same Open app action as the sidebar, restoring its app windows and parking the previous workspace. Focusing an already presented member leaves layouts and custom membership unchanged. New focus enrollment does not implicitly add custom-group membership. Paused, suspended, blocked, stale, minimized, and in-flight parking events do not trigger activation. The current foreground window is checked before acting, so old queued events cannot pull focus back. Native window eligibility continues to exclude our own windows, tool/owned windows, the desktop/taskbar, and cloaked windows. No keyboard or taskbar hooks are intercepted. See [focus checks](tests/liveness/FOCUS-TRACKING.md).

### Window exclusions and full-title hints

The shared window eligibility filter excludes LockApp.exe (Windows lock screen), ShellExperienceHost.exe (Windows shell interface), SearchHost.exe/SearchUI.exe (Windows Search), StartMenuExperienceHost.exe (Start menu), and desktop/taskbar classes. New journal enrollment checks the same policy, including saved-group reconnection; restoring or removing already managed sources remains possible. Existing saved group entries are retained rather than silently deleted: remove an old lock-screen entry explicitly. Unknown process identities keep the existing eligibility checks rather than excluding all inaccessible applications.

Add exclusions to src/window_exclusions.rs: a rule may match an exact executable basename, an exact window class, or both together. Matches ignore ASCII case, executable comparisons accept full Windows paths, and both supplied selectors must match. Empty rules never match; localized titles and broad name substrings are deliberately avoided. Executable identity lookup is shared with app grouping.

Flyout window previews, Spread cards, and list rows show the complete stored title on hover, for both open windows and closed placeholders. They use the existing immediate, DPI-scaled balloon style and wrap long titles; group hints share the same style configuration. Hover does not activate, reopen, or remove a window. Tips dismiss on pointer leave, scrolling, or flyout dismissal, and unchanged refreshes keep them stable. Native window title capture now accommodates titles longer than the old 511-character buffer. See [exclusion and title-tip checks](tests/liveness/EXCLUSIONS-TITLE-TIPS.md).

### Stable tiles and overlay footprint settings

Preview tiles reserve a consistent scrollbar gutter, so crossing the scrollable/non-scrollable threshold no longer changes their width or height. The unused gutter remains clear when scrolling is unnecessary; icon-rail sizing is unchanged. Resizing the panel still deliberately changes preview sizes.

Menu → Settings → Previews contains independent Hover preview and Window overview percentages. Both default to 100%, preserving the existing 760×520 and 900×640 logical-pixel targets respectively. Presets and a validated custom whole percentage support 50–200%; 100% is the per-setting reset. The percentage scales preferred width and height before Windows DPI scaling and monitor-bound fitting. It is not a percentage of monitor resolution or preview area. Larger choices can reach the available monitor limits and therefore look identical on small/high-scaling displays. Source aspect ratio remains preserved by the existing renderer. Both values autosave and older preferences load at 100%. The hover delay and noninteractive behavior remain unchanged. See [footprint checks](tests/liveness/PREVIEW-FOOTPRINTS.md).

### Native Settings and shared actions

Menu → Settings opens one modeless, resizable native window; repeated opens bring it forward. Closing/minimizing Settings does not stop SideStage. Sidebar, Previews, Appearance, Groups, and Advanced categories organize the existing preferences. A category dropdown replaces the left list at narrow widths, the content scrolls independently, and keyboard focus reveals off-screen rows. Settings has an ordinary taskbar/Alt+Tab entry; the sidebar retains its shell-panel behavior.

Valid changes apply and save immediately. Numbers save on Enter or leaving the field, including when closing Settings. Each preference shows its default, a Modified indicator when appropriate, and a per-setting Reset. Invalid edits stay inline without changing saved values. Save failures expose Retry; retries set an absolute value rather than toggling again. Save-only retries do not clear an unrelated native apply failure. Background editing reuses the existing color/opacity/swatches picker. Settings and sidebar controls use the same typed actions, and state changes made through either path stay synchronized. Reset affects preferences only, preserving managed windows, groups and recovery records.

The short sidebar menu keeps common window/group actions, auto-hide, Settings, Diagnostics, and restore/exit. Advanced Settings includes preview backend, monitor selection and docking repair.

Shared enrollment lives in ui/enrollment_ui with a pure enrollment intent/admission policy. Focus, group creation, minimize, and explicit parking share guard/capacity checks, capture/chrome creation, journal registration, rollback and preview insertion. Focus captures the current app layout; group creation preserves saved app layout and can reuse an already managed settled window. New flows select an explicit intent instead of duplicating setup. No recovery journal or crash-restoration semantics changed.

Removal language distinguishes Remove from this group (only that membership), Stop managing (restore and remove management/all custom memberships while keeping the app open), and Close window (request the app to close, allowing its own unsaved-work prompts). Compact Remove row buttons have explanatory hover hints; the overview footer and context menus explain the distinction. With enrollment enabled, a later focus can enroll a stopped window again. See [Settings/action checks](tests/liveness/SETTINGS-SHARED-ACTIONS.md).

### Startup collection and focused replacement picker

Settings → Sidebar → Add all windows on startup defaults to On, including when loading older preferences. A normal launch posts one deferred request after the recovery guard, emergency hotkey and enrollment hooks are ready. It reuses the existing gated Add all action and its eligibility exclusions; benchmarks never collect desktop windows. Once the initial sources have finished verified parking, the managed Show desktop path leaves them parked and clears the workspace indicator. The Shell action is not toggled a second time, and no empty Return bookmark is created. Startup collection does not repeat after wake. Pause, guard failure, or activating a window during collection cancels completion; a ten-second timeout leaves normal sidebar/recovery controls available. Changing the preference affects the next launch. Already-minimized windows retain the existing Add all eligibility behavior.

Replace closed window now has a dedicated resizable native picker with the original title and group context, copied app icons, and full candidate-title hover hints. Single click selects; double-clicking a candidate, Enter, and Replace share one explicit confirmation path. Double-clicking blank space does not confirm an earlier selection. Cancel/X leaves membership unchanged. Existing identity/lifetime revalidation and the closed slot’s saved placement remain in force.

Opaque Settings painting no longer depends on borrowing Settings state. Both background erase and paint always draw, including reentrant layout/scroll callbacks. This addresses a skipped-paint cause of the reported artifacts; manual visual validation remains required. See [startup/picker/scroll checks](tests/liveness/STARTUP-PICKER-SCROLL.md).

Closed Settings dropdowns route mouse-wheel input to page scrolling without changing selections, including the narrow category selector. This applies even to a previously focused closed dropdown. Deliberately opened dropdowns and keyboard selection retain native behavior.

## Maximized activation verification

Managed activation keeps the existing restore path, then briefly verifies the actual maximized visible frame against its current monitor work area. Overflowing frames receive at most two nonactivating, position/size-only corrections within two seconds. Invisible resize borders are preserved; correctly fitted, normal, and snapped windows are not resized by this check. It uses no executable-name exceptions. Checks are canceled when a source is parked, removed, restored down, interactively moved, suspended, or blocked by recovery. The timer exists only while checks are pending. Diagnostics includes the first/latest observation for the most recently checked source. Crash-recovery journal placement remains unchanged. See [maximized activation checks](tests/liveness/MAXIMIZED-ACTIVATION.md); The user confirmed ChatGPT first activation through app/custom groups and compatibility with other apps and normal/snapped windows.

Opacity clipping is centralized for sidebar, toolbar, overview, Spread, and peek rendering. See the [rendering-path audit and regressions](tests/liveness/OPACITY-CLIPPING.md).
