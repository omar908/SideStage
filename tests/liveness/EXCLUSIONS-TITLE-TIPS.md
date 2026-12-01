# Window exclusions and full-title tooltips

## Manual checks

- Open/dismiss the Windows shell surface that previously enrolled ShellExperienceHost. It should stay out of Stage Manager; ordinary Explorer windows should still enroll. Remove any previously saved shell-host entry explicitly.

- With enrollment enabled, lock Windows and unlock again. The lock-screen app should not enroll, while a normal newly focused window and a minimized window still do. Repeat after sleep/resume if practical.
- Remove an already saved lock-screen entry explicitly. Existing group membership is preserved by migration; do not expect old placeholders to disappear automatically. Exclusion never prevents recovery/restoration of an already journaled window.
- Open a custom group with long-titled live windows and closed placeholders. In the flyout, hover names in the list and their previews: both display the complete stored title, including Unicode, spaces and ampersands, with the same appearance and immediate timing as group hints.
- Repeat with the list collapsed and with Spread. At narrow widths and elevated display scaling, titles wrap instead of inheriting the ellipsis from the row/card.
- Move from one entry to another, blank space, and another control; scroll the list/grid; dismiss with Escape or click outside. Tips must update/dismiss without lingering or flickering on periodic refresh.
- Verify clicks still Open only for available windows; closed entries remain inert except Replace/Remove. Tooltips must not change keyboard focus, group membership or layout.

## Extension contract

Add a Rule to src/window_exclusions.rs. executable selects an exact basename (for example example.exe), class selects an exact native class, and setting both requires both. Give a reason for Diagnostics/enrollment errors and add a positive/negative test. Never add a broad substring or localized title match. Missing executable identity does not match an executable rule; independent class rules still apply. No user-configurable exclusion UI is introduced in this change.

## Automated coverage

Exclusion tests cover Windows paths, mixed case, near-name nonmatches, missing identity, preserved desktop/taskbar rules, combined selectors and invalid empty rules. Native tooltip tests retrieve a 1,000+ character Unicode title from the Windows tooltip control, verify stable updates and dismissal, and exercise live/closed flyout entries without changing selection/actions. Existing group-tooltip tests continue to verify the shared styling. Run cargo fmt --all --check, cargo clippy --locked --all-targets --all-features -- -D warnings, and cargo test --locked --all-features.
