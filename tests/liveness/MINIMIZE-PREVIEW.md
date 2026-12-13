# Initial minimize preview: manual regression

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally, then run:

```powershell
.\target\minimize-preview\release\stage-manager-prototype.exe
```

No desktop automation was run. Use a visibly changing terminal/counter that
previously stayed live once activated and re-parked; browsers remain a separate
known limitation.

1. With DWM selected, minimize an unmanaged changing source. Its card briefly
   says Preparing preview / Parking, then shows the expected image and continues
   updating without clicking it first. Check no focus is stolen. A brief inactive
   restoration can be visible while Windows processes the transition.
2. Repeat with a maximized source, several fresh windows, and a managed active
   source after resizing/moving it. Confirm normal/maximized working layout returns
   on activation and no duplicate cards appear.
3. Compare first enrollment with later switching/parking on the same source.
   Inspect useful content changes, not merely an unchanged static window.
4. Click a preparing card quickly: it activates and must not be parked later by
   an old timer. Remove/Stop/normal exit during preparation: no late source move.
5. Pause while preparing: queued enrollments are discarded, already journaled
   preparation can finish. Resume only enrolls subsequent minimize actions.
6. Close a source during preparation. If a source refuses restoration or clamps
   its off-screen position, setup times out within three seconds and attempts
   to return it; an error is reported instead of endlessly retrying. If restoration
   fails, the recovery controls/journal remain available.
7. Repeat with WGC selected in Diagnostics. Capture starts only after setup and
   only for visible cards. Switching backend during preparation must not move
   sources or bypass the pending setup.

Record app, initial restored/maximized state, first-enrollment image and useful
content updates, observed focus/flicker, later-switch comparison, and errors.
Settled geometry does not prove fresh pixels; manual liveness validation remains
required. Do not interpret this as a universal fix for frozen browser previews.
