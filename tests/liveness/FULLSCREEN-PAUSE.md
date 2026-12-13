# Optional fullscreen pause

Basic game pause/resource-release checks accepted. Use a disposable workspace for additional coverage; the feature defaults to On and saved Off choices remain Off.

1. Open Settings > Sidebar and enable Pause while a fullscreen app is active. Confirm autosave, Reset to On, and persistence after restart.
2. Maximize an ordinary app, resize it, and use snapped layouts: the sidebar and reserved space must stay available.
3. Focus an exclusive-fullscreen game on the sidebar monitor: the sidebar, flyout, and hover peek disappear, and its desktop reservation is released. There is no automatic enrollment or group switching while paused.
4. Repeat with a borderless-fullscreen game. Switch back using Alt+Tab and taskbar; the first selection should work. Return to the game several times.
5. Leave fullscreen or exit the game: restore the previous sidebar layout, width, side, and auto-hide choice without activating a group. Existing managed windows and group memberships are retained.
6. Repeat with icon rail, preview tiles, auto-hide on/off, and hover peek/flyout open before entering fullscreen.
7. Manually pause enrollment first, then enter and leave fullscreen: enrollment must stay paused. Normal exit and the recovery hotkey must still work.
8. If available, test different scaling and monitors. Fullscreen on another monitor does not hide the sidebar; only the sidebar monitor is affected.
9. Disable the option: existing behavior remains, with Windows fullscreen appbar notifications lowering the sidebar's topmost status.

Do not treat a maximized window filling the desktop work area as fullscreen. Detection compares the foreground window with full monitor bounds, excludes maximized windows and Windows shell interfaces, and uses existing native foreground events plus the one-second housekeeping timer. It uses no injection or game hooks.

## Resource release

On pause, unregister primary sidebar thumbnails, clear group thumbnail caches, and dispose peek/flyout windows and their compositor resources. Layout and sleep/wake refresh must not recreate them while paused. On exit, recreate only valid, app-visible source registrations; overlays reopen on demand. Workspace membership, geometry, recovery heartbeat, and fullscreen detection stay resident.

- Open flyout/Spread and hover peek before the game test. Repeat game/desktop transitions and confirm every preview still works; close a source during pause and ensure it is not revived.
- Repeat after sleep/wake, with icon rail and auto-hide, and with enrollment manually paused.
- Native lifecycle check: `cargo test --locked native_thumbnails_are_unregistered_on_every_pause_cycle -- --ignored`. This creates invisible owned windows and verifies each old DWM thumbnail handle is invalid after release, over 100 cycles. Pure lifecycle tests also exercise 500 release/recreate cycles and failed recreation/retry.
- Read-only window properties `StageManager.FullscreenPaused` and `StageManager.PreviewResourcesReleased` are set while paused and removed on resume, for scripted verification without changing game focus.

This is resource-lifetime validation, not a claim of zero process memory, zero GPU activity, or immunity to future leaks. CPU/GPU/memory measurements for the actual game workload remain separate.
