# Sleep/resume tracking regression checks

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Use disposable windows with unsaved work closed. Record Windows version, monitor layout/scaling, preview backend, docking side, auto-hide setting, sleep duration, and actual result for each check. Run with DWM first; WGC remains an experimental comparison.

## Normal operation

- Minimize a new window: it enrolls once, with a usable preview. Switching, removing, and Restore all/stop retain latest layouts.
- Pause enrollment, minimize another window, and confirm it is not enrolled. Resume and minimize a different window: enrollment works again.
- Existing managed app/custom-group layouts, independent placement, membership, and closed placeholders remain intact.

## Sleep and wake (primary regression)

1. Manage several windows, with one active and others parked. Include a custom group; note placements.
2. Sleep Windows for at least 30 seconds, then wake it. Wait a few seconds for displays to settle.
3. Confirm windows were not unexpectedly restored by the guard, sidebar desktop space is reserved correctly, and previews resume according to the source app's rendering behavior.
4. Minimize a previously unmanaged window: it enrolls without restarting Stage Manager. Open/switch existing windows and verify their layouts.
5. Repeat the sleep/wake cycle. Check both Left/Right docking and auto-hide on/off as practical.
6. Repeat with enrollment explicitly paused before sleep: it stays paused after wake; explicit Resume restores enrollment.
7. If practical, sleep immediately after minimizing a window: wake must not cause a timeout solely because of time asleep, duplicate enrollment, or a stranded source window.

## Display and safety behavior

- With the same physical monitor layout, routine work-area changes must not restore all windows or stop enrollment.
- If available, disconnect/rearrange a monitor or change resolution: the intentional safeguard restores windows and stops enrollment. Use Resume explicitly afterward. Record any restoration error shown in Diagnostics.
- If capture/hooks cannot refresh, retries stop after three attempts and Diagnostics explains the failure. Resume remains available for retry; repeated failures must not silently create a new recovery session.
- Retain existing controlled crash/watchdog smoke checks: a genuine awake heartbeat freeze, parent exit, and emergency recovery still restore original journaled placements. Do not deliberately terminate both UI and guard together.

## Automated coverage

Run cargo fmt --all --check, cargo clippy --locked --all-targets --all-features -- -D warnings, and cargo test --locked --all-features. The regression contracts cover awake timeout vs sleep, guard failure latching, stale/wrapped event timestamps, self-generated minimize exclusion, paused intent across suspend/resume, old-source disposal before replacement, failed installation/retry, duplicate resume coalescing, parking deadline suspension, and physical topology vs work-area changes. Native sleep/GPU recovery still requires the checks above; unit tests do not simulate a full Windows power transition.
