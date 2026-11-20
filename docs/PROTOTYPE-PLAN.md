# Native preview experiment — proposed

## Decision to make

Can Windows-composited live previews coexist with unobtrusive, recoverable window
placement at acceptable idle and active overhead? Choose the rendering/UI toolkit
after this experiment. The lab uses Win32 controls/GDI and DWM directly, through
windows-sys. This does not commit the product to hand-written Win32 UI.

## Acceptance targets

- Every tested placement restores after exit/crash/watchdog intervention.
- Journal write or guard startup failure prevents window mutation.
- Reused/closed source identities are not restored as unrelated windows.
- Empty-panel CPU target: below 0.1% of one core averaged over at least 60 s;
  preliminary 15 s samples are useful but not conclusive.
- App + guard working-set target: below 30 MiB in the empty panel. Working sets
  can count shared pages twice; record private bytes too for a product benchmark.
- Live-preview results and whole-system DWM/GPU costs are measured, not assumed.
- No global keyboard hook, focus on hover, always-on-top window, or desktop
  rearrangement on startup. Ctrl+Alt+F12 is an explicitly registered rescue hotkey.

## Manual matrix

Record source app, Windows build, GPU, display resolution/scaling, mode, whether
the preview changes, source behavior, recovery, CPU, memory, and DWM/GPU change.

| Dimension | Cases |
| --- | --- |
| Sources | Demo counters; browser download/video; terminal output; Explorer copy |
| Mode | Visible baseline; off-screen; minimized; hidden |
| Displays | Single; secondary left/above primary; mixed scaling; unplug/reconnect |
| Scaling | 100%, 125%, 150%, 200%, 225% where available |
| Lifecycle | Restore button; rescue hotkey; close UI; kill UI only; UI stalls |
| Load | Empty panel; one changing preview; four; sources alone without panel |
| Exceptions | Maximized, protected video, elevated app, source closed while tracked |

Use unsaved-work-free test windows first. Expected limitations must be recorded,
not solved by granting administrator privileges or weakening recovery.

## Results

Automated recovery and local baseline results are recorded in
`docs/LOCAL-RESULTS.md`. Manual source liveness and real mixed-monitor hardware
testing are pending. CI does not claim to validate a live interactive desktop.

## References

- [DWM thumbnails](https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw)
- [DwmRegisterThumbnail](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmregisterthumbnail)
- [SetWindowPlacement](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowplacement)

The prototype intentionally leaves out automatic app grouping/staging, animation,
virtual-desktop support, tray/settings polish, and update distribution.

## Manual feedback and proposed preview policies

Manual testing confirmed that minimizing a source directly through Windows can
stop its thumbnail updating. This is a source-window rendering limitation;
changing the cadence of DWM property updates does not make the source redraw.

Proposed product policies, not implemented yet:

- Live: DWM-composited previews when the source continues drawing.
- Snapshots: a separate capture/cache backend for periodic or event-triggered
  refreshes; retain the last successful frame and label stale/unavailable output.
- Icons only: no thumbnail capture/rendering for the lowest preview overhead.

A frozen last-frame option can share the snapshot cache. Never restore/focus a
minimized source automatically just to refresh its preview. Stored frames should
remain in memory by default. Measure capture CPU/GPU cost before adopting an
interval, and evaluate capture behavior per source/app state. No universal live
preview guarantee for minimized apps is made.

Remove selected is implemented now: restoration must succeed before releasing
the thumbnail, freeing one of the four slots. A regression test checks failure
retention, successful removal, selection clamping, and slot reuse.
