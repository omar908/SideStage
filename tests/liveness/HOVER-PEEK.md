# Passive sidebar hover peek

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Status: implemented; manual acceptance pending on codex/hover-peek.

## Behavior

- In preview layout, hover a visible individual window thumbnail for about 500 ms to show a large preview beside the sidebar. The overlay uses the existing detail_preview renderer and stays inside the selected monitor work area.
- It is a non-activating tool window, without taskbar/Alt+Tab presence. Showing or inspecting it does not move, restore, raise, focus, minimize, hide or re-park the source window. Browser/source throttling limitations remain unchanged.
- Leaving the original thumbnail dismisses the peek immediately, including moving toward the enlarged peek. Moving to another thumbnail dismisses the old peek and starts a fresh dwell.
- Escape dismisses and prevents reopening on the same thumbnail until the pointer leaves/re-enters. The visibility timer observes Escape while pending/open; it does not intercept the active application's key handling.
- Only clicking the original thumbnail routes through the existing identity-checked Open only action. The enlarged peek is disabled for input and returns a transparent hit test. Peeking never opens the whole app.
- Menus, full flyouts, resizing, scrolling, layout/docking/backend changes, hidden sidebar, source closure and Stop/exit dismiss the overlay. Auto-hide follows the sidebar pointer normally.
- App headers, empty tile space and icon rail do not guess a source and do not open a peek or flyout on hover. Their existing click/right-click actions stay intact. Header/rail peek remains a separate UX discussion.
- Menu → Hover peek toggles it; enabled by default and saved in preferences.json. No additional polling runs while no hover is pending and no peek is open. Pending/open tracking uses a bounded 50-ms timer; WGC uses a 100-ms redraw timer only for its visible peek.

## Manual checklist

1. Close the old prototype and start this build. Park two or more windows in an app. Hover one individual sidebar image for half a second. Check the peek appears and the source stays parked, with keyboard input still going to the previous foreground app.
2. Move off the thumbnail toward the peek: it should disappear immediately. Re-enter and check a fresh 500 ms delay. Move quickly across thumbnails: no premature peek; dwelling on another member should show the correct source.
3. Press Escape while hovering the thumbnail. It should dismiss without immediately reopening. Leave/re-enter the thumbnail to rearm.
4. Check the enlarged peek cannot be interacted with or retain itself on hover. Click the original thumbnail before and after the dwell expires: both must open only the correct member. Other parked/shown members should retain their current behavior.
5. Hover app headers, blank tile areas and icon rail icons: no peek/full flyout should appear. Right-click still opens the regular overview, with no peek obstructing it. Spread should work normally.
6. Test Left and Right docking, 100%/225% scaling if available, and tiles near the bottom of the monitor. The peek must fit inside the work area and open toward available space.
7. With auto-hide enabled, inspect a peek and then move away. Leaving the thumbnail must dismiss the peek immediately, and the sidebar must hide normally. Resize/scroll or open Menu while a peek is open and check it dismisses.
8. Disable Hover peek in Menu, hover several thumbnails and verify nothing opens; restart to check the preference. Re-enable and retest.
9. Close/remove a source while peeking, change backend, Stop, and exit normally. No stale overlay should remain. Optionally test WGC and a changing terminal, remembering that some source apps naturally freeze.

## Automated coverage

Pure tests cover dwell, immediate departure dismissal, source/enrollment identity changes, cancelled hover, Escape rearming and blocked state. Hidden native tests cover non-activation, disabled input and transparent hit testing. Existing preference, recovery, Spread, clipping and docking tests remain enabled. No real source windows are manipulated by these tests.
