# Stage Manager: native Rust prototype

A Windows 10/11 experiment for live window previews, low idle overhead, and
recoverable window placement. This is a preview lab, not a finished automatic
Stage Manager. The final UI toolkit has deliberately not been selected.

## Run

Requires Rust stable and the Windows MSVC build tools. No administrator rights,
WebView, Node.js, startup registration, or application network requests.

```powershell
cargo build --release --locked
.\target\release\stage-manager-prototype.exe
```

The sidebar starts empty, **docked to the left edge and above normal windows**.
It reserves screen space through the Windows appbar API so maximized apps fit
beside it. Choose another display with the monitor dropdown in **Diagnostics**. Resize its width;
it reanchors to the edge when you finish moving/resizing. Full-screen apps are
allowed above it when the Shell reports full-screen mode.

**Minimize an eligible app** to enroll it and park its restored window off-screen.
Automatic enrollment starts enabled. It watches new minimize events, not every
foreground change, and does not collect windows already minimized at startup.
Normal titled top-level app windows are eligible; the prototype itself, desktop,
taskbars, owned/tool/no-activate windows and cloaked windows are excluded.
Elevated/protected apps may reject enrollment. The source is briefly restored
without activation before parking; a transition may be visible. Minimize enrollment
now confirms restored geometry and then off-screen placement on timer ticks before
rebuilding its preview. The card says Preparing preview during setup. Failure to
complete within three seconds attempts to restore/unmanage the source and reports
an error. Explicit activation/removal/stop takes precedence over pending parking. Windows Minimize
All/Show Desktop can generate eligible minimize events too. **Pause minimize →
sidebar** disables automatic enrollment while keeping existing cards usable.
**Resume** re-enables it. No code is injected into other processes.

You can also select a window and click **Add and park**. The sidebar supports up
to **128 managed windows**, with fixed-size cards and a mouse-wheel/native
scrollbar. Cards stay in the list while active. **Single-click a card** to activate
its source and park the previous active managed source. Merely clicking an
unmanaged app does not park it; minimizing it explicitly enrolls it. The Shell
may resize other maximized windows to fit the newly reserved work area.

Cards show an app icon, a readable window title, and a separate app/state line.
The active managed card has a highlighted header and an explicit **Active** label.
Visible titles refresh once per second. Apps without a window/class icon use a
generic application icon. Icons are copied and cached in memory, not persisted.
Each card has its own native **Remove** button: it restores that source to its
latest working layout and unmanages it without first activating it or closing it.
**Restore all / stop**, including Ctrl+Alt+F12, restores sources, clears cards,
pauses enrollment, and releases reserved space. Resume or manual Add can reserve
it again; manual Add alone leaves enrollment paused. Close restores sources,
releases the reservation, and exits. Restore failures keep recovery available.

Working position/size/show state is remembered when parking and immediately
before removal/stop/exit. The original placement remains journaled for crash/
watchdog recovery. Newly enrolled minimized windows use their pre-minimize normal
or maximized show state, inferred from Windows placement flags, as the baseline.
Screen-coordinate normal rectangles accompany new records so appbar work-area
changes can be accounted for; old journal records remain readable.

The panel still appears in Alt+Tab and the taskbar. If you minimize the panel
itself, enrollment pauses and reserved space is released; use Resume after
bringing it back. Ctrl+Alt+F11 raises only the panel. There is no focus on hover.
Use the sidebar **Diagnostics…** button for backend selection, placement
experiments, monitor selection, app/guard CPU and memory, and selected-source
capture counters/errors. It opens a separate resizable, modeless window; closing
it or pressing Escape hides diagnostics without stopping the sidebar. Reopening
keeps its control selections. Tab works within both windows. **Activate selected**
and **Remove from sidebar** remain available there and reuse sidebar actions.
Applying the Minimize experiment is excluded from automatic re-parking.

See [the sidebar checklist](tests/liveness/SIDEBAR-FLOW.md) and
[the docking/enrollment checklist](tests/liveness/DOCKED-SIDEBAR.md).
For the cleaner sidebar UI, see [diagnostics and card checks](tests/liveness/CARDS-DIAGNOSTICS.md).

## App organization and custom groups

The default is **By application**. Use **View… → All windows / By application**
to organize ungrouped windows into collapsible app sections with app icons and
window counts. This view does not create shared activation/minimize behavior.
Custom groups appear as separate named sections, without duplicate app cards.
Groups/view choices are session-only; Stop and exit clear them.

**View…** also provides three layouts for manual comparison:

- **Preview cards:** larger thumbnails and familiar window cards (default).
- **Compact previews:** shorter rows with smaller thumbnails.
- **Titles only:** icons, titles, state, and actions; thumbnails are hidden and
  WGC sessions stop until previews are enabled again.

Expand all / Collapse all applications creates a quick overview of app sections.
The next newly enrolled window expands its own app section. Layout changes affect
presentation only: app sections do not activate/park as a group, and custom group
membership/behavior is unchanged. Choices remain session-only. See
[the layout comparison checklist](tests/liveness/APP-UX-COMPARISON.md).

A card's **…** or right-click menu offers New group, Move to group, and Ungroup.
Membership changes do not move windows. Each window belongs to at most one custom
group. Group headers have **Activate** and **Park group**. Activation restores
members at remembered layouts and focuses the last-used member. Clicking a member
focuses that member; already-shown members keep their current geometry. Switching
to another stage parks the previous shown managed set, with rollback on failure.

Minimize stays per-window and retains membership. Park group explicitly parks the
whole set. Per-card Remove restores/unmanages only that source. Group **…** offers
Rename, Ungroup all (keep managed), and Restore windows and remove group. Apps are
never closed. Empty named groups remain available for assignment or removal.

**Groups… → Group open windows…** reviews eligible non-minimized windows currently
on the desktop. Selected rows default to all; click/Space to include or exclude,
name and confirm. It tracks the selected workspace without rearranging it.
Existing membership of selected windows is reassigned. Parked, minimized, hidden,
system and unsupported windows are not silently collected. Source identity/state
is rechecked after review; partial enrollment errors are reported.

Menus/prompts keep recovery timers running. Crash records stay per-window;
normal removal/stop/exit remembers every shown member's latest layout. Parking now requests the saved displayed outer dimensions, including maximized
and edge-snapped/stretched frames. Native maximized restore rectangles remain
separate, and normal/snap restoration uses saved on-screen bounds. Windows snap
layout/group metadata is not recreated.
See [manual grouping checks](tests/liveness/GROUPING.md) and
[full-size parking checks](tests/liveness/FULL-SIZE-PARKING.md).

For recognizable, changing source windows, run this in another terminal:

```powershell
.\target\release\stage-manager-prototype.exe --demo
```

It creates four independent test windows with counters/progress bars. Refresh
the panel's source list and add these windows. Close them when finished.

## Finding the panel during exploration

The panel now uses a normal application window, so it appears in **Alt+Tab** and
has a taskbar button. Minimize and Show Desktop do not terminate the prototype;
use either route to bring only the panel back.

- **Ctrl+Alt+F11**: show/restore and focus the panel without restoring its sources.
- **Ctrl+Alt+F12**: restore the windows managed by the prototype.
- **Close / Alt+F4**: restore managed windows and exit.

If another app owns Ctrl+Alt+F11, the startup notice/console reports it; Alt+Tab
and the taskbar remain available. Closing is still exit, not hide-to-tray. The
historical automation-window build feature is retained as a compatibility no-op.
This exploration UX does not choose the final product's taskbar/tray behavior.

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

1. Add and park a source, then activate its card for the visible baseline.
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

The **Preview** dropdown switches all cards between **DWM** (default) and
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
.\target\release\stage-manager-prototype.exe --recover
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
telemetry remain active. Window enumeration is explicitly refreshed.

```powershell
.\target\release\stage-manager-prototype.exe --idle-benchmark
```

This opens an empty panel for 65 seconds, discards five seconds of CPU warmup,
prints a 60-second CPU measurement, then closes automatically. It does not change any other
windows. No benchmark should be run concurrently with another lab instance.

To register four changing demo sources automatically for a short active check:

```powershell
.\target\release\stage-manager-prototype.exe --live-benchmark
```

This runs for 20 seconds (five seconds of warmup), closes the panel, and stops
only its own demo-source process. It never moves your existing windows.

These figures exclude Windows DWM and the source apps. Live previews can increase
their GPU/power use even when our process CPU stays low. Compare Task Manager's
CPU/GPU/power readings before and after adding one and four changing sources.
Also compare the demo sources running without the panel, to separate their cost.
See [the experiment plan](docs/PROTOTYPE-PLAN.md) for the test matrix and decision.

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
.\target\release\stage-manager-prototype.exe --smoke-test
```

The desktop smoke test manipulates **only its own temporary fixture windows**.
It verifies DWM registration, normal-exit restoration, forced-process-exit
restoration for all three modes, and the heartbeat-timeout recovery path. It
checks visibility, original position/size, and journal completion. It does not
prove that thumbnail contents remain live. Requires an interactive Windows
desktop. Fixture journals stay in a printed temporary directory for inspection.

CI checks formatting, lints, unit tests, and release compilation and uploads an
unsigned prototype executable. Interactive DWM smoke tests are manual/local.
No release publishing, autostart, or installer has been added.

## Modules

- `model`: serializable recovery records and thumbnail geometry.
- `platform`: Win32 identity, placement, monitor enumeration, and DWM wrappers.
- `recovery`: journal, watchdog, startup recovery, and single-instance lifecycle.
- `sidebar`: transactional stage switching and rollback.
- `groups`: membership, application organization, and row geometry.
- `sections`: native section controls.
- `dialogs`: native grouping menus and reviewed workspace selection.
- `ui/group_actions`: group commands and validated workspace enrollment.
- `parking`: asynchronous minimize-enrollment readiness and timeout policy.
- `dock`: Shell appbar work-area reservation and cleanup.
- `minimize`: out-of-context minimize/geometry notifications.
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
