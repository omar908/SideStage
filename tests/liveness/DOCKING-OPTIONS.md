# Left/right docking and hover targets

Status: accepted after manual testing of Left/Right docking, hover presets and separate hint/trigger bounds.

## Options

- Menu → Docking side → Left (default) / Right. The appbar reserves the selected edge. Resize from the edge facing the desktop: right edge when docked left, left edge when docked right.
- Menu → Auto-hide hover target → Visible line only (exactly one physical pixel), Narrow (1.5 logical pixels, default), Standard (3), Wide (6), Custom (0.5–32 logical pixels).
- Logical widths are converted once at the DPI boundary and rounded to at least one physical pixel. Visible line only stays exactly one physical pixel at every scaling level. The faint line stays one physical pixel with all presets.
- Custom uses the existing native prompt with numeric validation. Invalid values keep the prompt open; Cancel keeps the previous target. Select Narrow to return to the default.
- Settings save automatically across restarts and executable folders. First-run defaults are Left/Narrow with auto-hide off; its delay is unchanged (650 ms).
- Side/target changes preserve the preview/icon layout, working placements, enrollment state and source actions. An open flyout closes when options change. Auto-hide remains enabled if it was enabled.
- Top docking is deferred; it needs a horizontal layout rather than a mirrored sidebar.

## Accepted auto-hide behavior

The configured hover target is a real reserved desktop strip, not just a trigger over application content. Keep this behavior deliberately:

- The preset/custom width controls the Shell work-area reservation and the full hover target on the selected side. Maximized/work-area-aware windows leave this strip clear.
- A wider setting exposes more desktop along the edge and can look more noticeable. This visible reserved space is expected and accepted; the app-drawn hint remains one physical pixel wide with the same opacity.
- Hovering anywhere inside the reserved strip reveals the panel. The panel opens over the desktop while the reservation stays at the configured strip width; revealing/hiding does not repeatedly change the usable work area.
- Turning auto-hide off reserves the full panel width again. Restore all/stop and normal exit release the reservation.
- Left and Right share this behavior. Preserve it when adding layouts or future docking positions.

## Shared implementation

The pure panel_geometry module owns Side, target presets, validation, strip/overlay geometry, resize hit regions and icon mirroring. A native property publishes the selected side for reentrant Windows sizing/painting callbacks without borrowing App. The hidden window is always one physical pixel wide, without a resize frame; the Shell reservation separately defines the hover bounds. The existing visibility timer checks those bounds instead of relying on the painted window footprint. Dock owns only appbar reservation/placement. The existing auto-hide policy handles timing on either side, and the existing flyout placement already chooses the available side. The options menu is extracted from the root window procedure; custom input reuses the native prompt with a validation callback and no modal App borrow. Stage actions and recovery remain shared.

## Manual checklist

1. Start with Left/Narrow and auto-hide off. Check the current preview layout and Add all behavior.
2. Switch Right in both preview and icon modes, then back Left. Resize from the inward-facing edge, including switching between previews and rail. App/window actions and scrolling should behave the same.
3. Open the flyout near the top/bottom on either side; it should open into the desktop, remain inside the monitor work area and dismiss normally. Test individual-window and app actions.
4. Enable auto-hide on each side. Check the arrow mirrors and indicates the click action, and that the faint line appears at the outside monitor edge. Leaving/revealing must not change source focus or repeatedly resize maximized windows.
5. Try every hover preset at 100% and 225% scaling if available. Visible line only must require the outermost physical pixel; Narrow/Standard/Wide should grow with scaling on both sides. Approach slowly from the desktop and pause within each target: wider presets must reveal before the pointer reaches the faint line. The painted line must remain identical in width, opacity and position with every preset. The exposed reserved desktop strip should grow/shrink with the preset; maximized windows should leave it clear, and revealing/hiding should keep the reservation stable. Changing the preset must not turn auto-hide on or off.
6. Enter custom 0.5, 2.5 and 32. Check the menu reports the value. Try blank, text, negative, NaN and values above 32: validation should keep the dialog open. Cancel, then verify the previous setting remains selected. The panel must stay open throughout the prompt.
7. Switch sides with auto-hide enabled, reopen, and disable it. The normal panel width should return on the selected side. Check Ctrl+Alt+F11 and Restore all/stop.
8. Maximize a managed app, park it, change docking side/width, and activate it. Its maximized bounds should match the current work area; restoring down should retain its normal size.
9. If multiple monitors are available, select monitors with different scaling and negative origins; check the selected edge, hover width, and flyout placement.

## Automated checks

Pure tests cover Left/Narrow defaults; fixed physical versus scaled logical targets; valid/invalid custom values; strip and overlay anchoring on negative and positive monitor origins; preset hover detection independently of the fixed one-pixel hidden window; inward resize hit regions; icon mirroring; and right-docked flyouts with regular/auto-hide work areas. Existing rendering, action, recovery and auto-hide timing tests remain enabled.
