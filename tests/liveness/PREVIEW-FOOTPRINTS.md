# Stable sidebar previews and independent overlay footprints

## Sidebar threshold

- In preview mode, keep the panel width fixed and add/remove app or custom-group tiles until scrolling becomes necessary, then unnecessary again. Existing preview widths and row heights must remain identical; only scrolling and offset should change.
- Repeat at a narrow preview width and a wider one, Left/Right docking, auto-hide off/on, and laptop scaling such as 225%. An unused scrollbar gutter remains clear when no scrolling is needed.
- Resize deliberately: previews should still adapt. Shrink to the icon rail and expand again; its existing width and controls remain intact.

## Separate sizes

- Menu → Preview sizes → Hover preview: compare 75%, 100% Standard, 125% and 150%. Hover a mini-preview for 500ms. The enlarged preview stays noninteractive, leaves source windows untouched, and disappears on leaving the mini-preview.
- Adjust Window overview independently and right-click an app/custom group. Check the spatial view, list, Spread and actions at smaller/larger sizes. Closed placeholders and full-title hints still work.
- Set custom values such as 90% for hover and 135% for overview, restart, and confirm both persist independently. Select 100% in each submenu to restore standard targets. Cancel/X-close custom prompts and enter invalid values: existing settings must remain unchanged and the panel must remain usable.
- Test low resolution/high scaling and Left/Right docking: overlays fit within the monitor work area. Increasing percentage may stop visibly enlarging them once available space is exhausted. Width and height targets scale; text and controls keep their normal DPI-scaled size.

## Automated coverage

Scrollbar geometry is compared on both sides of the threshold across panel widths and DPI scales, including 225%. Percentage tests cover default/independent sizes, old preference defaults, invalid input, menu-command isolation, and screen fitting across multiple resolutions, scales, negative origins and docking sides. The existing atomic preference round-trip test now persists different hover/flyout sizes and still verifies recovery data is untouched.

Run cargo fmt --all --check, cargo clippy --locked --all-targets --all-features -- -D warnings, and cargo test --locked --all-features. Manual results for this feature are pending.
