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

The panel initially previews nothing and moves no windows. Choose a window and
click **Add preview** (up to four). Select a card with one click; double-click to
restore it and switch to its source. **Remove selected** restores a managed
source first, then removes its thumbnail and frees a slot for another window.
A failed restoration keeps the preview available for retry. Use the monitor dropdown to move the panel
between displays. Use Tab to reach the native controls.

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

## Compare preview modes

1. Start with **Preview only / restore**; the source remains in place.
2. Select a card and **Move off-screen**, then **Apply to selected**.
3. Restore it before comparing **Minimize** and **Hide**.
4. Observe whether the counter, video, or download progress still changes.

The point is to establish which apps keep rendering in each state. DWM gives us
live thumbnail relationships, not a guarantee that every application will
continue drawing while hidden, minimized, or occluded. A stale/black preview is
a test finding; it does not mean the source window is lost. Off-screen mode
refuses maximized sources: restore the source first. Protected/DRM content and
higher-integrity apps may be unavailable. DWM remains the default backend.

**Restore selected**, **Restore all**, and **Ctrl+Alt+F12** return managed windows.
If the global hotkey is already taken, placement experiments are disabled.
Closing the panel restores windows. Changing display configuration also requests
restoration. The prototype does not reserve work area or replace Windows shortcuts.

## Compare DWM and Windows.Graphics.Capture

The **Preview** dropdown switches all cards between **DWM** (default) and
**Windows.Graphics.Capture (10 fps)**. Existing sources keep their placement;
switching backends does not restore, minimize, or move them. Startup failures
retain the previous backend and show an error, rather than silently falling back.
Removing cards, switching back to DWM, or exiting closes their capture sessions.

WGC needs supported Windows capture APIs (including cursor exclusion, Windows 10
2004 or newer), capture permission, and hardware D3D11. Windows may show a capture
border. The prototype leaves that privacy indicator enabled. Protected content
and elevated apps can reject capture or show blank frames.

This implementation polls a two-buffer free-threaded frame pool at up to 10 fps,
reads GPU frames back to CPU, downsizes them to at most 640×480, and paints them
with GDI. It keeps one CPU image per source and writes no images to disk. Cursor
capture is disabled so pointer motion cannot masquerade as content changes.
Capture continues while the panel is minimized, but painting pauses. DWM has no
capture/repaint timer; WGC intentionally incurs extra work. This is a **liveness
experiment**, not a fair power comparison against a future GPU-only WGC renderer.

Each WGC card shows samples received, samples whose downsized pixels changed,
and elapsed time since the last sample/change. A rising sample count alone does
not prove useful source content is live; inspect the visible fixture counter too.
Small changes may disappear during downsampling, and animated decorations can
change while the useful content remains stale. No-frame periods preserve the
last image and increase its age. Errors appear on the card; retry by switching
back to DWM and then WGC.

See [the manual comparison checklist](tests/liveness/WGC-COMPARISON.md).

## Recovery foundation

Before changing a source, save its original WINDOWPLACEMENT with an atomic,
flushed journal replacement. Identify it using its HWND, PID, process creation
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
- `capture`: worker-owned WinRT/D3D11 capture and bounded frame cache.
- `preview`: selectable DWM/WGC rendering.
- `ui`: temporary native controls and preview panel, replaceable later.
- `demo`: changing source windows for manual tests.
- `smoke`: isolated desktop recovery experiments.

MIT licensed. A separate project from Clippy-board; no code or settings in that
application are changed by this prototype.
