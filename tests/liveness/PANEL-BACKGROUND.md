# Explicit soft panel appearance and custom backgrounds

Status: implemented; manual acceptance pending.

## Behavior

The visible sidebar deliberately uses a subtle Windows-following fill and a soft one-physical-pixel perimeter. It is drawn explicitly on every visible paint, with auto-hide enabled or disabled, rather than relying on a native-frame transition artifact. Light/dark preference still determines the default palette. The accepted hidden hint remains a faint one-pixel line, with its separately reserved hover strip unchanged.

Menu → Panel background provides:

- Default soft look: remove the custom override and return to the Windows-following default.
- Custom color: enter #RRGGBB (six hexadecimal digits, optional #). The initial custom opacity is 25%; changing an existing color preserves its opacity. The menu shows the normalized hex value.
- Opacity: enabled after choosing a custom color. Enter 0–100%; 0 is transparent, 100 is solid. The menu shows the selected value.

Color/opacity change only the sidebar background. Source previews, text, icons and action highlights keep their normal opacity. Native menu/toggle/app buttons use the same base fill as the root so there are no opaque button patches. Custom backgrounds replace local sidebar blur backings. Flyout and hover-peek materials retain their existing behavior. Windows contrast mode retains system colors; when compositor transparency is unavailable/disabled, the panel uses a solid fallback.

Preferences save automatically in preferences.json. Cancel or invalid input does not replace the previous value. No source placement/action, docking reservation, hover timing or removal flow changes are introduced.

## Manual checklist

1. Compare the default panel in preview and icon modes, auto-hide on/off, active/inactive, and Left/Right docking. The soft fill/border should be present consistently before and after hiding/revealing. The hidden one-pixel hint and reserved width should retain their accepted behavior.
2. Choose custom #202020, #FFFFFF and a saturated color. Inspect the whole panel including Menu, auto-hide toggle and app headers: no mismatched opaque rectangles should appear around controls.
3. Try opacity 0, 25, 50 and 100. Background should change while previews and text remain readable and opaque. At 100 the panel background should be solid; at 0 the background should be clear.
4. Enter invalid colors (#fff, #GG0000, text) and invalid opacity (-1, 101, decimals). Validation should keep the dialog open. Cancel should leave the old look unchanged.
5. Restart and verify color/opacity persist. Select Default soft look and restart to verify the override was removed.
6. Repeat in Windows light/dark modes and with transparency/contrast settings if convenient. Check auto-hide, peek, normal flyout/Spread and source activation still work.

Automated coverage validates input, premultiplied alpha at transparent/intermediate/solid values, persistence round trips, and native toolbar-background alpha while icon strokes stay opaque.
