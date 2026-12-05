# Startup collection, replacement picker, and scroll painting

Manual status: user tested startup collection, replacement picker, and Settings scrolling and reported all working. Automated tests never invoke Add all against your desktop.

## Startup

- Exit the previous prototype normally. Leave several ordinary application windows open, then launch this build. Add all windows on startup defaults On. Eligible open windows should collect once and finish parked, leaving the desktop visible and the sidebar usable. No second Shell toggle should restore them, and no empty Return bookmark should appear.
- Open an app/group afterward; positions, sizes, independent layouts, membership and normal switching still work. Restore all/stop and normal exit retain their recovery behavior.
- Turn the startup setting Off in Settings → Sidebar, exit, and restart. Open windows must stay where they are. Focus/minimize/manual Add all remain usable. Turn it On, restart, and confirm it persists.
- Search, Start, LockApp and ShellExperienceHost remain excluded. Already-minimized windows retain the current Add all behavior; this does not enroll every minimized application at startup.
- If practical, pause enrollment or activate a window while startup collection is pending: completion must not later park that new workspace. Sleep/wake must not run startup collection again. An incomplete collection times out without a second Shell action; emergency recovery remains available.

## Replacement picker

- Open Replace for a closed group member. The popup identifies the original title and group without an editable group-name field. Check app icons, candidate titles and full-title hover hints.
- Single-click a candidate: selection only. Confirm separately using double-click, Enter, or Replace; each should use the same replacement behavior and preserve the closed slot’s saved position/size.
- Double-click blank space after selecting a row: no confirmation. Cancel/X leaves membership intact. Closing the selected app while the picker is open should fail safely on confirmation instead of replacing a different window.
- Check narrow resizing, laptop DPI, light/dark Windows colors, and long/Unicode titles. The modal picker returns control correctly and does not activate candidate windows merely by browsing.

## Settings scrolling

- Repeat the exact scrolling sequence that showed fragments before, in both directions and while resizing. Test minimum height and laptop scaling including 225%; scroll with the wheel and scrollbar thumb.
- Switch categories, move focus with Tab/Shift+Tab, open/close dropdowns, and save/reset values. Text, buttons, and old positions should clear cleanly. Repeat after theme changes and inactive/active window transitions.
- Paint regressions exercise a real GDI surface while the Settings state is mutably borrowed, verifying that both root and content background erase still draw. These checks do not replace visual validation of the reported issue.

## Regression coverage

Startup tests cover opt-out/default persistence, safety gates, one-shot behavior, delayed completion, timeout, cancellation and no repeated desktop action. Picker tests cover explicit double-click/button/Enter confirmation, blank-space rejection, focus-notification rejection and original/Unicode candidate titles. Existing replacement membership/lifetime/layout tests continue to run.

Run cargo fmt --all --check, cargo clippy --locked --all-targets --all-features -- -D warnings, and cargo test --locked --all-features.

## Wheel-over-dropdown regression

- Scroll through Settings while the pointer crosses closed dropdowns, including Layout, Docking side, Group ordering, Backend, Monitor and the narrow category selector. The page scrolls; selections and preferences must stay unchanged, even if the closed dropdown was previously focused.
- Open a dropdown deliberately: normal list scrolling/selection still works. Arrow-key selection remains available.
- The native regression sends real wheel messages to each closed choice and verifies unchanged selection, no queued preference actions, and content scrolling.

## Sidebar toolbar boundary

- The dropdown wheel guard was manually tested and reported working.
- In narrow preview mode, scroll both app and custom-group tiles until their header icons pass behind Menu and the fixed toolbar. No black fragments should appear above the content boundary. Repeat while scrolling back and at 225% scaling; also check the bottom viewport edge and the icon rail.
- Native buffered-paint tests verify visible icon alpha after the drawing clip is restored, including partial/full toolbar occlusion and bottom clipping at 100%, 150%, and 225% scales.
- Follow-up: check the thin strips above and below Menu and + All against light and dark desktop backgrounds. Buffered background fills now write premultiplied color and alpha together across child-window clipping holes; a native regression covers excluded toolbar rectangles and nonzero buffer origins. Visual confirmation pending.
- Manual follow-up passed: the updated build no longer shows black strips around Menu and + All.

## Active-marker clipping follow-up

- A native pixel regression reproduced the active marker setting opaque alpha above the content viewport even though GDI had clipped its color drawing. This can create a thin black strip behind the fixed toolbar; it is separate from the previously corrected icon/background paths.
- Active-marker alpha now uses the same visible clip as drawing. The regression covers top/bottom clipping at 100%, 150%, and 225% scaling, together with app/group icon clipping.
- The background regression also inspects pixels after queued GDI work has flushed; that check passed before this change, so no background-fill redesign was made.
- Manual follow-up pending: activate a group and scroll its active tile behind Menu/+ All and the bottom edge. Check narrow previews, the icon rail, and group switching, including ChatGPT.

- Manual acceptance after centralizing opacity: the user confirmed toolbar scrolling, flyout/Spread, and hover peek work, with no black artifacts. See OPACITY-CLIPPING.md for the full audit and coverage.
