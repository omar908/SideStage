# Sidebar flow: manual acceptance

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the old lab normally, then run target/docked-sidebar/release/stage-manager-prototype.exe.
Use disposable windows first. No desktop automation was run for this change.

- Start empty: the sidebar reserves a screen edge; minimize enrollment is enabled. Add A and B with Add and park: each goes off-screen.
- Click A: it returns/focuses, and its card stays. Click B: A parks, B returns.
  Switch repeatedly; clicking the same active card does not park it first.
- Focus and move an unmanaged app: it stays untouched until explicitly minimized; no automatic parking
  occurs merely because foreground focus changed.
- Try restored, maximized, and manually minimized sources. Verify useful normal
  size while parked, latest working show state on removal/exit, and correct activation.
- Move/resize active A, switch away/back: latest position/size returns. Repeat
  with maximization and multiple switches. Click the already active card: no
  geometry reset. Remove, Restore all / stop, and normal exit preserve the latest
  working layout; only crash/watchdog recovery uses the original placement.
- Resize/move active A and immediately remove/stop/exit without switching first:
  its current layout is retained. Parked B restores its last working layout.
- Remove selected: latest layout restores, card disappears, source stays open, slot frees.
  Removing the active source leaves other parked sources managed until selected.
- Restore all / stop and Ctrl+Alt+F12: sources restore and cards clear. Add again.
- Switch DWM/WGC with active and parked sources: backend changes do not change
  source placement or the active managed identity.
- Close a parked/active source: its card disappears. Other windows stay unchanged.
- Close the sidebar: all sources restore. If a restoration fails, close is
  postponed with an error and cards stay available for retry.
- With disposable sources, terminate only the main process and leave its guard
  running; verify the original pre-management placement is recovered after several
  switches and layout changes (not the latest working layout).
- Repeat across monitors/scales, including negative origins and disconnects.
  Display-configuration changes restore all and end management.
- The docked panel remains above normal windows and reserves space. If minimized,
  it pauses enrollment and releases the reservation; Resume docks/enrolls again.
  It remains a taskbar/Alt+Tab window; Ctrl+Alt+F11 raises only the panel.

Record source app, display layout/scaling, action, expected/actual placement and
show state, any focus rejection/error, and recovery result. Asynchronous Win32
placement acceptance and foreground-focus success do not prove the final layout;
verify it visually. Browser previews may stop changing while parked.
