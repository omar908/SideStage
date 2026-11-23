# Passive sidebar hover peek

Status: implemented; manual acceptance pending on codex/hover-peek.

## Behavior

- In preview layout, hover a visible individual window thumbnail for about 500 ms to show a large preview beside the sidebar. The overlay uses the existing detail_preview renderer and stays inside the selected monitor work area.
- It is a non-activating tool window, without taskbar/Alt+Tab presence. Showing or inspecting it does not move, restore, raise, focus, minimize, hide or re-park the source window. Browser/source throttling limitations remain unchanged.
- Moving into the peek keeps it open. Leaving the thumbnail/peek allows about 220 ms to cross the small gap before dismissal. Moving to another thumbnail dismisses the old peek and starts a fresh dwell.
- Escape dismisses and prevents reopening on the same thumbnail until the pointer leaves/re-enters. The visibility timer observes Escape while pending/open; it does not intercept the active application's key handling.
- Clicking the thumbnail or peek routes through the existing identity-checked Open only action. Peeking never opens the whole app.
- Menus, full flyouts, resizing, scrolling, layout/docking/backend changes, hidden sidebar, source closure and Stop/exit dismiss the overlay. Auto-hide remains held open while peek is visible.
- App headers, empty tile space and icon rail do not guess a source and do not open a peek or flyout on hover. Their existing click/right-click actions stay intact. Header/rail peek remains a separate UX discussion.
- Menu → Hover peek toggles it; enabled by default and saved in preferences.json. No additional polling runs while no hover is pending and no peek is open. Pending/open tracking uses a bounded 50-ms timer; WGC uses a 100-ms redraw timer only for its visible peek.

## Manual checklist

1. Close the old prototype and start this build. Park two or more windows in an app. Hover one individual sidebar image for half a second. Check the peek appears and the source stays parked, with keyboard input still going to the previous foreground app.
2. Move to the peek across the gap. Read content and title; the peek should stay open without gaining focus. Move away and check prompt dismissal. Move quickly across thumbnails: no premature peek; dwelling on another member should show the correct source.
3. Press Escape on the thumbnail and while inside the peek. It should dismiss without immediately reopening. Leave/re-enter the thumbnail to rearm.
4. Click the enlarged peek, then repeat by clicking the original thumbnail before the dwell expires. Both must open only the correct member using the existing action. Other parked/shown members should retain their current behavior.
5. Hover app headers, blank tile areas and icon rail icons: no peek/full flyout should appear. Right-click still opens the regular overview, with no peek obstructing it. Spread should work normally.
6. Test Left and Right docking, 100%/225% scaling if available, and tiles near the bottom of the monitor. The peek must fit inside the work area and open toward available space.
7. With auto-hide enabled, inspect a peek and then move away. The sidebar must remain available while inspecting, then hide normally. Resize/scroll or open Menu while a peek is open and check it dismisses.
8. Disable Hover peek in Menu, hover several thumbnails and verify nothing opens; restart to check the preference. Re-enable and retest.
9. Close/remove a source while peeking, change backend, Stop, and exit normally. No stale overlay should remain. Optionally test WGC and a changing terminal, remembering that some source apps naturally freeze.

## Automated coverage

Pure tests cover dwell, grace, source/enrollment identity changes, cancelled hover, Escape rearming and blocked state. Hidden native tests cover non-activation styles/message handling and identity-preserving Open only routing. Existing preference, recovery, Spread, clipping and docking tests remain enabled. No real source windows are manipulated by these tests.
