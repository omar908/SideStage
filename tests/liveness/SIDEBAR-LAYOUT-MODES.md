# Sidebar layout modes

Status: implemented, automated checks completed; manual acceptance pending.

## Behavior

- Menu → Layout → Preview tiles (default): 260 DIP initially, The right edge can shrink to the 72-DIP rail width. Rows grow with available width, with a bounded height. Previews fit the union of that app's window bounds, preserving aspect, relative placement, overlap and topmost hit order. The flyout retains the full desktop map.
- Menu → Layout → Icon rail: 72 DIP at rest with app icons, window counts, an active outline and name/status tooltips. Click opens the app; right-click opens the existing flyout. These are the same native app buttons and actions used by Preview tiles, with captions retained for accessibility. Enter/Space keep native button behavior.
- Dragging the right edge to 100 DIP or less collapses previews into the rail, which snaps to 72 DIP on release. Widening the rail to 108 DIP returns to previews. The gap between thresholds prevents flicker. Both thresholds use logical units at the current display scale. Add all windows stays in Menu when a preview layout is too narrow for its toolbar button.
- Switching layouts dismisses the flyout, resets scrolling and preserves managed windows. Returning to previews restores the prior width. Choice is in memory for this run.
- Add all windows remains available in Menu in both layouts, with the existing empty-sidebar and rapid-click safeguards. The rail has a + All button below Menu, wired to the same native command and safeguards.
- Transparent labels use a thin contrasting text halo; preview/flyout frames use light and dark inner rings beside the normal/selected border. Windows contrast themes retain their palette. Source images and small icon badges remain opaque.
- The rail hides sidebar thumbnails; opening its flyout still uses the selected preview backend. No new source polling timer or global input hook is added.
- Auto-hide is off by default. Enable with Menu → Auto-hide or shrink to 48 DIP on release. It retains the current layout, reserves a 3-DIP edge and reveals an overlay without source actions or focus changes. Leave the panel for about 650 ms to hide; menus, flyouts, captures and resizing hold it open. A 100-ms visibility timer runs only while enabled. Ctrl+Alt+F11 also reveals it; Stop disables it. Hover peek is deferred.

## Manual checklist

1. With white, dark and busy wallpaper/windows behind the sidebar, check names, counts, Menu, flyout list/footer, borders and selected/hover states. Repeat in Windows light/dark modes and with a contrast theme. Check inactive appearance too.
2. Enroll several apps, including overlapping windows in one app. Check that thumbnails fill their tile better, retain aspect and remain live where the source app supports it. Click a member versus its app header and check the existing one-window/all-window behavior.
3. Drag Preview tiles down to the rail and back out; check no flicker and correct reserved work area after release. Resize Preview tiles narrow/wide, scroll a long list and open the flyout near the screen bottom. No preview should draw or respond outside its viewport. Check 100%, 150% and 225% scaling if available.
4. Switch to Icon rail. Check narrow reserved work area, icons/counts, hover names, active state, click-to-open-app and right-click flyout. Check list/Open only/Open app actions and Escape/click-outside dismissal.
5. Switch back. Prior preview width returns, previews remain clickable, and source placement/size is unchanged by switching modes. Repeat while an app is active, with a flyout open, and with no managed windows.
6. In the empty rail use Menu → Add all windows; repeat clicks remain guarded. Test native keyboard button activation and scrolling with more apps than fit.
7. Maximize an app, switch to another app so the maximized one is parked, resize the sidebar (including rail transitions), and return using the app header and Open only. Its maximized bounds should follow the current work area without toggling maximize manually. Also leave the maximized managed window shown, focus an unmanaged app, resize, then return through the sidebar. Check both widening and narrowing; restoring down should retain its normal rectangle.
8. In both layouts enable Auto-hide through Menu, then repeat by shrinking the rail to 48 DIP. Leave/hover the edge repeatedly. Check no source window or foreground focus changes on reveal; maximized windows retain the same work area while the panel hides/reveals. Keep a menu and a flyout open with the pointer outside the panel: neither should disappear. Resize, scroll, use + All, and disable Auto-hide. Repeat at 100% and 225% if available. Check Ctrl+Alt+F11, Stop and monitor selection; the sidebar must remain recoverable.
9. Check white/black-outlined Menu and Add all (+ All) controls in Windows light/dark mode on bright/busy backgrounds. No header blur should remain, including when Add all is disabled. Contrast themes should still follow Windows colors.
10. Remove a source, close its final window, pause/resume, Restore all/stop and exit normally. Latest source layouts should remain preserved.

## Automated coverage

Pure layout tests cover fitted bounds, negative monitor origins, preserved aspect/overlap/hit order, responsive row sizing and empty input. A hidden native-control test covers copied icon ownership, tooltip registration, caption/command identity across rail/preview mode and cleanup. Bitmap tests check light and dark outline pixels for flyout list rows (including selected), footer and buttons; child controls inherit the flyout palette, and contrast themes disable the halo. Existing stage/action/recovery and flyout tests remain in place. Tests do not manipulate the user's windows.
