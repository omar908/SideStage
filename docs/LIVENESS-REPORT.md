# Real-application liveness matrix — 2026-11-20

Status: browser and Explorer observations completed; terminal remains manual.
These are exploratory observations of this machine/session, not guarantees for
all apps or all browser engines. The browser tested was Zen (Firefox-based).
Mixed-DPI and multi-monitor behavior were not exercised in this run.

## Method

Used the native DWM backend with the automation-window feature, which exposes
the destination panel as a normal window for the desktop helper. At the time of this matrix, default builds
retained their tool-window style. A later exploration UX change makes normal app
windows the default for Alt+Tab/taskbar access. No thumbnail/capture implementation
was changed for either window-style adjustment.

Browser sources were disposable local pages: a real streamed HTTP response with
progress, and an HTML video playing a locally generated looping WebM. No remote
video, account, private document, or user download was used. Fixture telemetry
records only counters, video time and visibility in target/liveness-data.

Explorer copied 60,000 generated 4-KiB files (234.375 MiB). Copying was initiated
through Explorer, not a replacement copy utility. Each source was restored before
changing experimental placement. Observations compared two panel screenshots
with a six-second explicit gap plus tool overhead. No source activation or source
screenshot was used during those comparison gaps. Sources were reactivated only
after the sample to verify progress/restoration. The active/visible baseline was
established explicitly; an occluded destination capture is not a reliable baseline.

No performance conclusions are drawn from screenshot automation. It adds work
and can change foreground/occlusion conditions. The earlier unattended resource
samples remain separate.

## Observed thumbnail behavior

| Source | Visible baseline | Fully off-screen | Minimized by prototype | Minimized via Windows menu | Hidden by prototype |
| --- | --- | --- | --- | --- | --- |
| Browser streamed transfer | Changing | Stale | Stale | Stale | Stale |
| Browser HTML video | Changing | Stale | Stale | Stale | Stale |
| Explorer copy progress | Changing | Partially changing | Stale | Stale | Stale |

Detailed readings are in LIVENESS-RESULTS.csv. Its UTC timestamps identify when
rows were recorded, not exact per-frame capture times. Examples:

- Transfer visible: 27.19 → 30.88 MiB. Off-screen: 37.13 → 37.13 MiB
  while fixture telemetry later exceeded 43 MiB. Restoration caught up.
- Video visible: FRAME 44 → FRAME 39, with different colors; the frame number
  wraps because the clip loops. Off-screen stayed at FRAME 50 / 4.87 s while
  the background playback clock changed. A moving playback clock does not prove
  that decoded pixels are being rendered while hidden.
- Explorer visible: 22% → 34%. Off-screen: thumbnail title/chart advanced from
  around 40% to 49%, but a client summary field remained stale. This is partial
  updating, not proof that the complete client image stayed live.
- Explorer minimized through the prototype stayed at 60%; restoring subsequently
  showed later progress. Hidden stayed at 78%; restoration showed 94%.
- The first Explorer manual-minimize attempt reached 98% then completed during
  the comparison; that attempt is inconclusive and excluded. A repeat begun
  earlier stayed at 26%, and reactivation showed the underlying copy at 41%.

Browser telemetry reported hidden when its window was fully off-screen. This is
consistent with browser occlusion/background rendering behavior, but this run
was not a root-cause trace of the browser compositor. It does not establish that
all browsers or a different capture backend will behave identically.

## Restoration, lifecycle and cleanup

Prototype-controlled sources returned visually and resumed rendering on restore.
Exact real-app position/size restoration was not numerically asserted here;
the earlier owned-fixture recovery smoke tests cover those assertions.
Manually minimized sources were reactivated through Windows/automation, so this
run does not validate the prototype's click-to-unminimize path for external
minimization. The recovery journal was empty at the end.

Remove selected successfully freed the browser's slot, and a different preview
could be added. The four-slot logic has a unit regression; a full four-slot UI
replacement cycle was not performed in this matrix.

The first Explorer copy completed all 60,000 files. During cleanup after the
repeated manual-minimize observations, sending Escape as part of reactivation
requested cancellation of the second copy at about 41% (25,015 files copied).
Only generated data was involved. Do not use Escape to restore Explorer copy
progress in future tests: use a non-input restore/activation action instead.
This cleanup side effect occurred after the recorded stale-preview comparison.

All disposable preview, Explorer and extra browser windows were closed. The
local fixture server was stopped; generated copy data was removed. Browser
counter telemetry and the observation records were retained. The user's original
browser window remained open. No real user files were copied or deleted.

## Other prototype findings

- Panel card captions can remain stale while the native thumbnail updates;
  repainting only the telemetry strip does not refresh card titles. Consider
  targeted title-change notifications rather than restoring full-panel polling.
- Completion of an Explorer operation can hide/reuse its native progress window;
  do not equate completion with source-window destruction.
- Some accessibility reads and inactive-window screenshots were stale. Actions
  were verified visually, and explicitly foregrounded controls were used before
  each controlled trial. Initial failed titlebar-minimize input was excluded;
  actual Windows system-menu minimization was verified instead.

## Architectural implication / next experiment

DWM alone is not evidence for universally live sidebar previews. Keeping sources
fully off-screen can preserve some Explorer updates but did not keep these
browser fixtures live. Minimizing or hiding is unsuitable as a universal live path.

Before choosing the final UI toolkit, compare a Windows.Graphics.Capture backend
against DWM for the browser cases, using the same fixtures and measuring whole-
system CPU/GPU. Establish its behavior, permissions/indicators and failure modes;
do not assume it can force minimized/protected apps to draw. Keep fallback
policies explicit and avoid automatically restoring/focusing sources to refresh.

Then continue the mixed-DPI/recovery matrix and a thumbnail/control composition
spike. These results justify a capture-backend decision before a UI-toolkit
commitment. Proposed Live / Snapshots / Frozen / Icons-only modes remain unimplemented.

Terminal coverage is still manual because the computer-use workflow prohibits
terminal UI automation. No terminal application was automated in this run.

## Manual WGC comparison follow-up

The user tested the selectable Windows.Graphics.Capture backend and reported
the same behavior previously observed with DWM. No per-case app list, durations,
frame counters, or resource measurements were supplied for this follow-up, so it
is a qualitative observation rather than a completed comparison matrix.

For the tested setup, switching capture backends alone did not resolve the
liveness limitation. Source rendering or Windows occlusion behavior is a possible
explanation, not an established cause. Keep both backends available for further
manual discovery; do not infer universal behavior across applications.

## Additional manual findings and working direction

Subsequent user exploration distinguished application behavior:

| Source | Fully covered / overlapping other windows | Fully off-screen | Minimized / hidden |
| --- | --- | --- | --- |
| Browsers tested, including Zen (Mozilla-based) | Preview stopped updating | Preview stopped updating | Preview stopped updating |
| VS Code terminal | Continued updating | Continued updating through DWM | Reported to stop updating |
| Standalone terminal (application unspecified) | Continued updating | Continued updating through DWM | Reported to stop updating |
| Task Manager | Continued updating | Not established; user could not move it fully off-screen | Reported to stop updating |

These are qualitative manual observations, without recorded durations, Windows
build, display configuration, or resource samples. The terminal coverage above
supersedes the earlier pending-terminal note for this limited exploration; a
controlled matrix is still incomplete. Overlap did not prevent updates in the
tested terminals. Browser results must not be generalized to all applications.
Neither the responsible rendering layer nor the exact browser mechanism has
been isolated. WGC was reported to behave similarly to DWM; this is not a claim
that every row was independently repeated with both backends.

**Working direction:** use DWM with restored source windows parked off-screen.
Do not minimize or hide sources as the normal parking action. Keep WGC selectable
for experimental comparison, rather than replacing DWM. DWM retained the last
image naturally in the tested stale cases; no separate snapshot/cache mechanism
is required for this prototype. This observation is not a guarantee for every
source or lifecycle state. Do not infer a frozen source solely from unchanged
pixels, or automatically restore/focus a source just to refresh it.

The sidebar flow has since been implemented using Win32/GDI and DWM. Later manual
tests covered parking, grouping, sleep/wake, and high-scaling cases, but a controlled
mixed-monitor and whole-system resource matrix remains incomplete. See
[Release readiness](RELEASE-READINESS.md) for the current checklist.
