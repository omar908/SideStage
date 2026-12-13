# Full-size parking and edge-resize geometry

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally. Run target/full-size-parking/release/stage-manager-prototype.exe.
No desktop automation has been run for this change.

1. Start with a window at a recognizable normal size. Add/park and switch several
   times: normal size/position stays intact. Diagnostics reports actual parked
   outer size and saved outer size; they should agree when the app honors the request.
2. Maximize a source, then minimize into the sidebar for the first enrollment.
   Its parked size should match its previously displayed maximized outer size,
   not the smaller normal restore size. Activate: maximize beside the sidebar.
   Unmaximize manually: the normal restore rectangle should still be meaningful.
3. Snap to the right edge/half, or stretch the right edge manually, then minimize.
   Activate/switch: restore that displayed rectangle instead of an older normal
   rectangle. Repeat left/quarter snapping, vertical stretching, and resizing after
   first activation. Geometry is restored; Windows snap-layout membership is not.
4. Repeat with an already managed normal/maximized/snapped source and with custom
   group activation, Park group, member-only minimize, removal, Stop and normal exit.
   Latest bounds of non-focused shown members must survive too.
5. First-minimize preview still becomes useful without an activate/switch workaround.
   Check no source focus is stolen during enrollment and no extra visible size changes.
6. Resize/snap immediately before minimizing; compare with waiting a moment first.
   Native event history is best-effort; record any stale/missing-history cases.
   Pause/Resume: history is rebuilt when resuming, with restore-geometry fallback
   if pre-minimize displayed bounds were not observed.
7. If useful, compare different DPI monitors and WGC. Record app adjustments/clamps
   rather than assuming outer pixels or client area must always remain identical.
8. Disposable-source crash/watchdog follow-up: original geometry still restores;
   old journals remain readable. Closing/recreating a source must never apply old
   bounds to an unrelated process/window. Original baselines remain separate from
   later working-layout changes.

Record source app, normal/maximized/snap/stretch action, before/parked/returned
outer dimensions and position, preview usefulness, and any native size clamp.
