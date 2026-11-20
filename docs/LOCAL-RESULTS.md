# Local prototype results — 2026-11-20

Environment: local interactive Windows desktop; Rust 1.96.0; windows-sys 0.61.2;
optimized MSVC release build. This is an exploratory sample on a working machine,
not a controlled power or battery benchmark. The initially measured release executable was
365,056 bytes (about 357 KiB), before the preview-removal addition. No WebView runtime is used.

## Checks completed

- Formatting and strict Clippy checks passed.
- Four unit tests passed: safe preview removal/slot reuse; scaled thumbnail fitting; journal schema/identity
  validation; atomic journal replacement and preservation of corrupt input.
- Native DWM thumbnail registration and source dimensions passed.
- The desktop fixture rejected a mismatched process creation identity; a valid
  restore retired the recovery marker.
- Normal-exit restoration passed.
- Forced UI-process termination restored off-screen, minimized, and hidden
  fixture windows to original visibility, position, and size.
- Eight-second heartbeat timeout restored the fixture and completed the journal.
- UI benchmark windows closed without leaving their guard process running.

Only test-owned source windows were manipulated by automated tests.

## Resource samples

| Scenario | CPU, percent of one logical core | Peak combined working set | CPU interval |
| --- | ---: | ---: | ---: |
| Early empty panel, full repaint each second | 0.2081% | 19.29 MiB | 60.1 s |
| Final empty panel, telemetry-strip repaint only | 0.0519% | 19.27 MiB | 60.2 s |
| Early four changing demo previews | 0.1037% | 19.33 MiB | 15.1 s |
| Final four changing demo previews | 0.1043% | 19.34 MiB | 15.0 s |

These numbers include only the preview panel and recovery guard. They exclude
DWM, the demo/source processes, and other system GPU activity. Shared working-set
pages may be counted twice. CPU counters have finite resolution, and a small
sample may report zero. No claim of zero power use is made.

The refined empty-panel sample meets the proposed <0.1%-of-one-core CPU and
<30-MiB working-set targets on this machine. A single passing sample does not
establish behavior on other hardware or power configurations.

## Pending manual evidence

- Confirm changing pixels in previews by looking at real application progress.
- Compare rendering behavior in visible, off-screen, minimized, and hidden modes.
- Check mixed-DPI monitor movement, 225% scaling, and display reconnection.
- Record DWM/source CPU/GPU and battery impact with and without previews.
- Check elevated apps, protected content, fullscreen apps, and focus behavior.

No final UI toolkit decision has been made. The current panel is deliberately
replaceable; the recovery and Windows integration modules are separate.
