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
higher-integrity apps may be unavailable. There is no screenshot capture loop.

**Restore selected**, **Restore all**, and **Ctrl+Alt+F12** return managed windows.
If the global hotkey is already taken, placement experiments are disabled.
Closing the panel restores windows. Changing display configuration also requests
restoration. The prototype does not reserve work area or replace Windows shortcuts.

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
The normal message loop blocks between events; there is no continuous repaint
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
previews. A capture-backend comparison is the next experiment.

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
- `ui`: temporary native controls and preview panel, replaceable later.
- `demo`: changing source windows for manual tests.
- `smoke`: isolated desktop recovery experiments.

MIT licensed. A separate project from Clippy-board; no code or settings in that
application are changed by this prototype.
