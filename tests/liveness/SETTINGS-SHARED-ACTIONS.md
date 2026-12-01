# Shared enrollment, native Settings, and removal language

Manual status: user tested the revised build and approved merging. Scrolling artifacts still occur and are explicitly deferred to the next feature branch; the repaint changes are not a complete visual fix. The agent runs regression tests against synthetic native controls; it does not automate your staged applications.

## Enrollment regression

- Focus a new eligible window: it enrolls in place, stays focused, and preserves size/position. Minimize it: normal verified parking still works.
- Create a group from currently staged/open windows; add another through Edit members. Existing managed settled windows are reused without duplicates. Independent saved app layouts are preserved while custom layouts change.
- Try an enrollment while the source is still in initial parking: existing rejection remains. Guard/hotkey/capacity failures must not begin native source setup. Normal removal/stop and emergency recovery preserve their prior behavior.

## Settings window

- Menu → Settings opens one window. Repeat: the existing instance comes forward. Switch to other apps: Settings stays open. Minimize and reopen; X/Escape closes only Settings, leaving the sidebar and managed windows intact.
- Verify all five categories and settings: Sidebar layout/side/auto-hide/reveal width; Previews hover toggle and two independent sizes; Appearance existing color/opacity/swatches editor; Groups ordering; Advanced backend/monitor/Diagnostics/docking repair.
- At wide sizes categories appear on the left; narrow sizes use the dropdown. Resize to minimum dimensions at 100% and laptop scaling (including 225%). Content scrolls, footer remains reachable, and Tab/Shift+Tab reveal focused off-screen inputs/reset buttons. Space toggles checkboxes; arrow keys select choices. Text editing keys retain normal behavior.
- Change a valid setting: effect is immediate, default/Modified state updates, and Saved appears on its row. Change via the sidebar auto-hide control or resize into/out of the icon rail: Settings reflects it. Layout switching preserves the auto-hide preference.
- Numbers save on Enter/blur, including after clicking X or changing category. Invalid numbers show inline errors and do not apply. An unfinished edit is preserved when other settings update. Correct it and commit, or Reset that row.
- Reset each setting independently; confirm unrelated preferences, group membership/layouts, and recovery remain unchanged. Appearance reset retains saved color swatches. Restart the app and confirm preferences persisted.
- Color picker: Current swatch, opacity, HEX, saved swatches and eyedropper retain behavior. X/Cancel restores interaction with Settings and sidebar; Apply updates both through the shared action.
- When docking is stopped, enabling auto-hide shows an apply error rather than falsely marking it Saved. Resume enrollment from the sidebar, then Retry. Repair docking provides visible result text in Settings.

## Reported interaction regressions

- Verify the Auto-hide and Hover peek inputs visibly show a checkbox and On/Off text. Toggle both after a Windows theme/settings refresh; their native checkbox behavior must remain intact.
- With auto-hide enabled, switch Preview tiles → Icon rail → Preview tiles, including while the panel was hidden. Auto-hide stays enabled, the expanded width fits the selected mode, and reveal/hide still works.
- Scroll repeatedly in narrow Settings, reverse direction, and resize. Text/buttons must repaint cleanly without leftover fragments.
- Open the monitor dropdown and select its already selected item several times. No Diagnostics window opens, no monitor action is queued for unchanged selection, and the popup does not move while open. Open Diagnostics intentionally from its button to confirm it still works.
- Save changes, X-close Settings, and reopen. Successful Saved labels clear; unresolved validation/apply/save errors remain actionable.
- Open Search and Start, then return to an ordinary app: SearchHost, SearchUI and StartMenuExperienceHost must not enroll. Existing saved entries require explicit removal.

## Removal semantics

- Hover compact Remove buttons: the hint explains membership-only removal. Remove a live member or closed placeholder: only that group changes; the app and other memberships remain.
- Stop managing from the overview menu: restore the live window and drop all managed/custom memberships without requesting app closure. A later focus may enroll it again while enrollment is running.
- Close window: the application receives its normal close request, including any unsaved-work prompt. Existing closed-placeholder handling remains. Removing a group still leaves windows managed.

## Automated checks

Run cargo fmt --all --check; cargo clippy --locked --all-targets --all-features -- -D warnings; cargo test --locked --all-features. Coverage includes enrollment intent differences/reuse/admission gates; per-setting defaults and invalid changes; absolute/coalesced retries; native numeric blur/reset/dirty-edit synchronization; small-window scrolling and focus visibility; save-only vs apply-error feedback; recoverable atomic save failures preserving recovery data; existing group/removal/placement/recovery regressions. Interactive shell timing and visual layout require the checks above.
