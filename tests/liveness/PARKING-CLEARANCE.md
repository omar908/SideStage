# DPI-aware parking clearance

> Backend note: WGC comparisons below are historical; current builds use DWM only.


1. At the laptop's high display scaling (especially 225%), stage the Android emulator with its attached side menu visible. Minimize it for first enrollment; neither the main frame nor attached menu should peek out at the left edge.
2. Open the emulator, then switch to another app/group to park it. Repeat through Park group and per-window Park. Return to the emulator each time and verify its original displayed size/position and side menu remain usable.
3. Repeat with a freely resized, snapped, and maximized source. Initial parking requests its saved outer size; any corrective move must only translate the actual settled window, without repeatedly resizing it.
4. Switch back rapidly while a park is settling. The source should open normally and pending checks must not move it away again. Test removal, Restore all/stop, and normal exit during settling.
5. If available, test an app that grows or adjusts itself after movement. The final frame must meet the full clearance, not merely lie one pixel beyond the desktop edge. A resisting source gets at most three position corrections over a three-second verification period; a failed normal parking action restores it and reports the failure.
6. Try 100%, 150%, and 225% scaling, including a DPI-unaware app. The 256-logical-pixel margin is 256, 384, and 576 physical pixels respectively. With multiple monitors, the target is beyond the leftmost edge of the entire virtual desktop, including negative origins; source-monitor clearance remains fixed while parking.
7. Diagnostics → Move off-screen should use the same margin and verification. Switching diagnostics to Restore, Minimize, or Hide cancels the previous check rather than correcting the deliberately changed state.
8. Existing DWM/WGC previews, group layouts, restored source geometry, and crash/watchdog recovery remain functional. Console launch behavior is intentionally outside this change.

Automated tests cover margin scaling and DPI-unaware sources, negative desktop origins, changed final width, stable full-clearance proof, bounded corrections/timeouts, and preserved source-DPI clearance after movement. They do not operate real user windows.
