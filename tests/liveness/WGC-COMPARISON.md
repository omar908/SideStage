# Manual DWM / WGC comparison

Historical experiment: WGC has been removed. These steps document the old comparison
and are not supported by current builds. Use DWM and the current performance scripts.


No GUI automation is needed. Close the older prototype normally first. Build/run:

```powershell
cargo build --release --locked --target-dir target/wgc-comparison
.\target\wgc-comparison\release\stage-manager-prototype.exe
```

1. Start the existing browser fixture as described in README.md in this directory.
   Add one visibly changing counter/video source, keeping the panel visible.
2. Select DWM, observe for 10 seconds, and repeat with Windows.Graphics.Capture.
   Record useful counter/frame changes, blank output, or stale output.
3. For each backend repeat: fully covered by another window, a few pixels exposed,
   fully off-screen (Apply), manually minimized, minimized with Apply, and hidden
   with Apply. Restore between cases. Repeat the matrix with WGC started before
   occlusion and with WGC selected after occlusion; session timing may matter.
4. Verify the underlying task continues independently of its preview. Use a
   changing numeric fixture rather than pointer movement as evidence.
5. Resize the source and panel, move between monitors/scales, minimize/restore
   only the panel, close a source, remove/re-add a card, and switch backends with
   several cards. Check that errors are visible and capture indicators disappear
   after removal/switching to DWM/exit. Ctrl+Alt+F11 brings back only the panel;
   Ctrl+Alt+F12 restores managed sources.
6. Check normal-close recovery with each backend. Keep important work recoverable
   through Windows itself. Existing automated recovery fixtures are separate.

Suggested record (one row per observation):

| App / fixture | Backend | Capture started before/after state | Source state | Observation duration | Useful content changes? | WGC sample/change counts and ages | App + guard CPU / MiB | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | | | | | | | | |

WGC is capped at 10 sampled fps with CPU readback and a 640×480 maximum output.
Its resource use is not representative of an optimized GPU renderer. Frame and
change counters are supporting evidence only; verify the actual task counter.
Initial manual feedback reports the same behavior as DWM; see
[the report](../../docs/LIVENESS-REPORT.md#manual-wgc-comparison-follow-up).
The detailed per-case matrix remains unrecorded.
