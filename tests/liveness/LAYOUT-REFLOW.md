# Adaptive window layout manual checks

Use managed windows on the sidebar monitor. This feature deliberately leaves unmanaged windows alone.

1. Snap windows to Left/Right halves and all four corners. Widen and narrow the sidebar while each layout is visible. The windows should occupy the same portions of the remaining desktop without clipping behind the sidebar.
2. Repeat with Windows' thirds and other available Snap Layouts, including a divider adjusted to a custom split ratio. Application minimum sizes may constrain very narrow layouts.
3. Maximize a managed window, then cover it with an unmanaged window. Resize the sidebar and return to the managed window. It should already fit, and resizing should not activate or raise it over the unmanaged window. Verify its normal restore size remains usable.
4. Park snapped and maximized windows by opening another app/group. Resize the sidebar, then restore the originals. They should fit the new desktop area immediately.
5. Save different snapped arrangements for one source in two custom groups, plus its independent app layout. Change the sidebar width; each group/app restores its own arrangement with adjusted proportions. Repeat after restarting Stage Manager.
6. Move and resize a snapped window into a freely positioned rectangle, then switch away/back and change sidebar width. Its chosen size should remain unchanged. Also test a freely positioned window manually placed at an edge or shaped like a half-screen window without using Snap.
7. Resize repeatedly smaller/larger. Windows should not gradually drift, grow gaps, or change the group's relative split.
8. Repeat with Left and Right docking, preview/icon-rail widths, auto-hide enabled/disabled, and hover-target changes. Merely revealing/hiding an auto-hidden sidebar should not reflow sources because the reservation stays constant.
9. At 225% scaling, verify invisible frame borders do not create visible gaps or overlaps. If available, repeat on another monitor and a monitor to the left/above the primary; changing this sidebar must leave windows on unaffected monitors alone.
10. Remove a window, use Restore all/stop, and exit normally. Working geometry should remain sensible. Keep the original crash/watchdog recovery behavior; no recovery-journal baseline should be rewritten by resizing.

Automated coverage checks relative geometry across 100%, 125%, 150%, 200%, and 225% scaling, both dock sides, rail/preview widths, all corners, halves, thirds, custom split proportions, negative monitor origins, free-window rejection, persistence, and legacy pixel-only placements.
