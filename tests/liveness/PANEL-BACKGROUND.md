# Explicit soft panel appearance and custom backgrounds

Status: implemented; manual acceptance pending.

## Behavior

The visible sidebar deliberately uses a subtle Windows-following fill and a soft one-physical-pixel perimeter. It is drawn explicitly on every visible paint, with auto-hide enabled or disabled, rather than relying on a native-frame transition artifact. Light/dark preference still determines the default palette. The accepted hidden hint remains a faint one-pixel line, with its separately reserved hover strip unchanged.

Menu → Panel background provides:

- Default soft look: remove the custom override and return to the Windows-following default.
- Custom color: visual color field with a draggable selection marker and saturation slider, Current/New checkerboard-backed swatches, optional #RRGGBB entry, and an opacity slider. Apply commits the selected color/opacity; Cancel leaves settings unchanged.
- Eyedropper: hides the editor, captures one screen pixel on click, and returns to the editor. Escape cancels sampling. It briefly holds a desktop snapshot in memory for accurate sampling across applications and monitors; no image is saved.
- Save New as swatch: stores up to 12 unique color/opacity pairs; click a saved swatch to reuse it or select Remove selected swatch. Palette edits save on Apply and persist across restarts.
- Edit color and opacity: one shared menu entry. The slider ranges from 0 (transparent) to 100 (solid). Click Current to restore the starting color and opacity.

Color/opacity change only the sidebar background. Source previews, text, icons and action highlights keep their normal opacity. Native menu/toggle/app buttons use the same base fill as the root so there are no opaque button patches. Custom backgrounds replace local sidebar blur backings. Flyout and hover-peek materials retain their existing behavior. Windows contrast mode retains system colors; when compositor transparency is unavailable/disabled, the panel uses a solid fallback.

Preferences save automatically in preferences.json. Cancel or invalid input does not replace the previous value. No source placement/action, docking reservation, hover timing or removal flow changes are introduced.

## Manual checklist

1. Compare the default panel in preview and icon modes, auto-hide on/off, active/inactive, and Left/Right docking. The soft fill/border should be present consistently before and after hiding/revealing. The hidden one-pixel hint and reserved width should retain their accepted behavior.
2. Choose custom #202020, #FFFFFF and a saturated color. Inspect the whole panel including Menu, auto-hide toggle and app headers: no mismatched opaque rectangles should appear around controls.
3. Try opacity 0, 25, 50 and 100. Background should change while previews and text remain readable and opaque. At 100 the panel background should be solid; at 0 the background should be clear.
4. Open and close the editor repeatedly using Cancel, the title-bar X, Escape, and Apply. The sidebar must remain interactive after each close. Change the color and opacity, then click Current: both must reset to their starting values.
5. Drag the marker and saturation slider; load a saved/HEX/sampled color and verify the marker follows. Drag beyond the field and release: the marker should clamp to the edge and stop dragging.
6. Enter invalid HEX (#fff, #GG0000, text): Apply must disable. Correct it or choose a visual color. Cancel should leave the old look unchanged.
5. Pick a screen color outside the sidebar with the eyedropper (another app, wallpaper, and another monitor if available); repeat and press Escape to cancel. Save, reuse, and remove swatches; verify color and opacity travel together and persist after Apply/restart.
6. Check the panel background reaches the physical screen edge on both sides with auto-hide off/on, rail/small previews, and 100%/225% scaling. Resize from the desktop-facing edge: collapsing/expanding and maximized-window resizing must still work.
7. Restart and verify color/opacity persist. Select Default soft look and restart to verify the override was removed.
8. Repeat in Windows light/dark modes and with transparency/contrast settings if convenient. Check auto-hide, peek, normal flyout/Spread and source activation still work.

Automated coverage validates input, premultiplied alpha at transparent/intermediate/solid values, persistence round trips, and native toolbar-background alpha while icon strokes stay opaque.
