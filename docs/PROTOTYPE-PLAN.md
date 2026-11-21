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
`docs/LOCAL-RESULTS.md`. Browser/Explorer liveness findings are recorded in `LIVENESS-REPORT.md`;
terminal coverage and real mixed-monitor hardware testing remain pending. CI does not claim to validate a live interactive desktop.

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

## Next decision gates (priority order)

The current measurements justify continuing the native/DWM approach. They do not
select a final UI toolkit or prove live previews across source-window states.
Keep Live, Snapshots (interval/events), Frozen last frame, and Icons only as
proposed policies; do not implement them as part of these validation gates.

| Priority | Experiment | Evidence needed / decision informed |
| --- | --- | --- |
| 1 | Real source liveness: browser progress/video, terminal, Explorer copy; visible vs off-screen vs hidden vs minimized | Record changing/stale/blank and whether background work continues. Determines whether off-screen DWM can be the default live path and where fallback is required. |
| 2 | Real-window recovery and interference: remove/re-add after four slots, Restore all, rescue shortcut, close, kill UI only; manual move/minimize; source closes | Verify original placement/state returns and other windows/focus/Alt+Tab/taskbar behavior remain usable. Determines whether the current placement strategy is acceptable. |
| 3 | Multiple monitors: 225% and a different scale, negative origins, panel/source moves, disconnect/reconnect; sleep/resume | Verify usable panel sizing, thumbnail aspect, reachable restored windows, and safe handling of topology changes. Determines DPI/recovery requirements. |
| 4 | Whole-system cost: same sources alone, then one/four previews; repeat longer samples | Record panel + guard, DWM and source CPU/GPU, private memory, and power/battery observations. The current short active sample excludes most rendering cost. |
| 5 | Composition spike after gates 1–4: native thumbnail with overlaid label/close button, clipping, hover, resize and simple transition | Establish which effects DWM can compose acceptably and what renderer integration is required. Then compare candidate native UI toolkits against this concrete constraint. |

Use disposable sources for termination tests and stop only the main prototype,
leaving its guard alive. Avoid expanding this into a polished settings/theme UI
or automatic staging before the evidence above is recorded.

We can discuss broad architectural options now. A toolkit decision should wait
for the liveness/placement results and composition spike. If reliable off-screen
liveness fails for representative apps, explicitly evaluate a capture backend
rather than assuming any toolkit or refresh timer will solve it.

## Liveness gate outcome

See [LIVENESS-REPORT.md](LIVENESS-REPORT.md): the browser sources froze fully
off-screen, while Explorer only partially updated. Next compare capture backends
for the same browser fixtures before committing to a universal live-preview path.
Keep the toolkit decision open; no preview-policy implementation is added here.
