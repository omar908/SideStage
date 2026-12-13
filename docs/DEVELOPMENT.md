# Development and validation

Run commands from the repository root. Regular builds use committed icon assets;
Inkscape is needed only to regenerate them. See [icon assets](../assets/branding/README.md).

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
See the [release checklist](RELEASE-READINESS.md) for current validation work; the [original experiment plan](PROTOTYPE-PLAN.md) preserves earlier decisions.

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
higher-integrity apps may be unavailable. DWM is the preview renderer.

**Remove from sidebar**, **Restore all / stop**, and **Ctrl+Alt+F12** return managed windows.
If the global hotkey is already taken, placement experiments are disabled.
Closing the panel restores windows. Changing display configuration also requests
restoration. The sidebar reserves work area while docked; Windows shortcuts remain available.

## Preview rendering

DWM is the only renderer. The former Windows.Graphics.Capture comparison was removed:
it did not improve the observed app liveness, added CPU readback work, and exhibited
handle growth during repeated mode switching. Sidebar previews, hover peek, the flyout,
and Spread use the same native thumbnail wrapper. Icon rail hides sidebar thumbnails;
hover peek can also be disabled. Windows still composes the desktop and source apps
continue their own work.

The [performance report](PERFORMANCE-2026-12-11.md) and historical liveness notes retain
the earlier measurements. WGC-only steps in historical checklists are no longer runnable.
Current performance commands accept only DWM or a sources-only baseline.

## Historical evidence

[Original prototype plan](PROTOTYPE-PLAN.md), [local baseline results](LOCAL-RESULTS.md),
and [liveness findings](LIVENESS-REPORT.md) preserve earlier experiments. Their
measurements are not current release benchmarks. Current acceptance is tracked in
[release readiness](RELEASE-READINESS.md).

## Repeatable layout performance measurements

See [performance scripts](../tests/performance/README.md) for fixture-only CPU,
memory, and GPU comparisons without loading user preferences or moving user windows.
The [December 11, 2026 report](PERFORMANCE-2026-12-11.md) records results and limits.
