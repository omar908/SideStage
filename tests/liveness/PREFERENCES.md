# Saved UI preferences

Status: implemented; manual acceptance pending.

Preferences are versioned JSON at %LOCALAPPDATA%\StageManagerPrototype\preferences.json, alongside but separate from recovery.json. They contain only UI choices, not managed-window identities, titles or content. Preview width is logical/DPI-independent, with the current monitor limiting actual displayed width. The selected monitor uses its device label; a missing monitor falls back to the first available monitor.

Saved choices: preview width, preview/icon layout, docking side, auto-hide enabled, hover target (including custom), hover peek enabled, custom sidebar background color/opacity, preview backend, monitor, and Actual layout title-list visibility. Explicit changes save immediately; width saves on resize completion. Atomic replacement prevents partial writes, unchanged snapshots do not rewrite the file, and failed reads fall back to defaults with a diagnostic status. Benchmarks ignore and do not write preferences. Recovery state, source placement, enrolled membership and transient source selection are not preference data.

The first run defaults remain Left, Narrow 1.5, preview layout at 260 logical pixels, DWM, list visible and auto-hide off. Old builds never saved these settings; they cannot be recovered retroactively. Source recovery still uses its existing independent journal/guard flow.

## Manual checks

1. Resize to a recognizable width, choose Right and a custom hover target, enable auto-hide, and change list visibility in Actual layout. Exit normally, reopen this build, and verify those choices return.
2. Switch to icon rail and exit/reopen. Confirm the rail returns; selecting Preview tiles should restore the prior preview width. Repeat with auto-hide off.
3. Launch the executable from another build folder after closing the running instance. Confirm settings carry over. The preferences file path should stay the same.
4. Optionally change backend and monitor, exit/reopen, and verify both. If a saved monitor is unavailable, the panel must remain accessible on an available monitor. Test another display scale if available.
5. With many Explorer windows, open Spread, scroll through partially clipped long titles, and check More above/below never overlaps the titles or their outlines. Top/middle/bottom cues and card clicks should still work.

Automated tests cover default/partial-schema validation, persisted round trips and replacement, invalid-file fallback, independent recovery data, and clipping title rectangles away from cue rows. Manual testing remains responsible for actual DWM rendering and restored native window size/placement.
