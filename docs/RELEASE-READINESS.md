# Release readiness

This is the current status checklist. The original prototype plan and local
performance results remain historical evidence, not current acceptance claims.

## Release status

- v0.1.4 is prepared on this branch; tag it only after merging to main. Publication
  and the v0.1.3 → v0.1.4 update still need validation.

- v0.1.0 was published successfully and installed by the user.
- Installer, manual update checks, and automatic-check opt-out were manually accepted.
- v0.1.1 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.0 to v0.1.1 and reported success. This confirms the first real
  two-version update; it does not claim offline/failure-path or every OS scenario.
- v0.1.2 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.1 to v0.1.2 and reported success.
- v0.1.3 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.2 to v0.1.3 and reported success.
- The selected product name is **SideStage**, a Windows window manager inspired by
  macOS Stage Manager. The user supplied the final charcoal/mint window-stack SVG.

## App exclusions (released in v0.1.2)

The user manually tested app exclusions, preserved saved-group placeholders, and
allowing apps again in Settings, and reported success.
These changes are included in published v0.1.2.
See [app-exclusion checks](../tests/liveness/APP-EXCLUSIONS.md) for the extended checklist.

## Mixed group membership (released in v0.1.3)

All windows app rules and specific-window members can be mixed in one group.
The user manually accepted All windows/Specific windows behavior, X-close, the
inclusion summary, and top-right flyout actions. Extended lifecycle checks remain
available in the manual checklist. See [manual checks](../tests/liveness/GROUP-APP-MEMBERSHIP.md).
These changes are included in published v0.1.3; the v0.1.2 → v0.1.3 update
was manually accepted.

## Implemented

- Native Win32/GDI sidebar with DWM previews; WGC remains an experimental comparison.
- DPI-aware off-screen parking, app grouping, shared-window custom groups with
  independent saved layouts, manual ordering, and explicit closed-window replacement.
- Mixed All windows app rules and Specific windows membership, with persistent
  Not running slots, a shared create/edit flow, and direct flyout editing.
- Preview and icon-rail layouts, left/right docking, auto-hide, hover peek, spatial
  overview, scrollable Spread, and full-title tooltips.
- Native Settings with immediate saving, per-setting resets, background editing,
  persisted preferences, and shared sidebar actions.
- Persistent user app exclusions, reversible Settings management, and saved group
  placeholders that preserve excluded apps’ layouts.
- Focus/minimize enrollment, taskbar/Alt+Tab reconciliation, system-window exclusions,
  sleep/wake tracking refresh, and appbar reservation repair.
- Default-on startup collection with opt-out, managed Show desktop/Return, and
  recovery guard, journal, emergency restore, and single-instance protection.
- SideStage window titles, executable, installer, portable archive, and product metadata.
  The old updater asset name remains an identical compatibility download.
- Optional Start with Windows (default Off), visible in Task Manager Startup apps;
  Windows owns its state. Collect open windows on launch remains separate (default On).
- Console-free application launches. Explicit commands reuse an existing terminal;
  ordinary startup failures use a dialog. Background recovery workers do not show dialogs.

The user manually accepted the latest startup collection, replacement picker,
Settings scrolling and wheel guard, and sidebar clipping corrections. Earlier
feature-specific evidence and procedures live in ../tests/liveness/.

## Known limitations

- Preview liveness depends on the source application. Tested browsers can stop
  updating when covered or off-screen; DWM/WGC switching did not resolve that.
- Recovery is best effort, not an absolute guarantee. Killing both app and guard,
  corrupting the journal, privilege differences, and unresponsive sources remain risks.
- Display topology changes restore windows and pause enrollment rather than silently
  rearranging them across a new configuration.
- Reopened apps create new window identities: exact saved-window slots require
  explicit replacement. All windows app rules can include newly observed eligible
  windows without launching the application or guessing old-window identity.
- GitHub-hosted releases and authenticated in-app updates are published. The real
  v0.1.0 → v0.1.1, v0.1.1 → v0.1.2, and v0.1.2 → v0.1.3 install/restart flows
  were manually accepted;
  interrupted/offline update scenarios and additional OS configurations remain
  separate validation.
- Windows publisher signing is intentionally not included. Update signatures do
  not remove Windows publisher/SmartScreen warnings.
- The app, installer, and uninstaller use the supplied SideStage icon. The user
  manually accepted the icon and startup settings. No logo is added to the sidebar.
- Task Manager approval storage is Windows-specific; its handling is isolated and
  rejects unknown formats. Real sign-in and OS toggle checks remain manual.

## Next release checks

- [x] Manually confirm console-free normal launch, Settings/Diagnostics, window switching, and normal exit.
- [ ] Confirm emergency restore and visible startup errors on this build.
      See [launch checks](../tests/liveness/RELEASE-LAUNCH.md).
- [ ] Rerun the latest interactive fixture recovery smoke suite locally. Hosted CI
      checks compilation/tests, not a real DWM desktop.
- [ ] Validate mixed-DPI monitors, reconnect/unplug, elevated applications, and
      Windows appearance/accessibility fallbacks where hardware permits.
- [ ] Repeat idle and many-window measurements for the current build, including
      source/DWM GPU load and a battery comparison. Old baseline numbers do not apply.
- [ ] Review keyboard/accessibility behavior in Settings, groups, and the overview.
- [ ] Review lifecycle, painting, and shared-action ownership for concrete defects;
      retain token checks and recovery safeguards.
- [x] Choose SideStage, GitHub-hosted installer/portable distribution, and free update signatures.
- [x] Integrate the user-supplied SVG as a multi-resolution Windows icon.
- [x] User manually accepted the application icon and startup settings.
- [x] User manually accepted flyout toggling in preview and icon-only modes.
- [ ] Complete any remaining installer-upgrade, sign-in, Task Manager, and OS-specific
      cases from the [startup checklist](../tests/liveness/SIDESTAGE-STARTUP.md);
      general Settings acceptance does not claim every matrix case.
- [x] Add tagged release publishing and installation/removal/recovery instructions.
- [x] Publish the first signed update feed (v0.1.0).
- [x] Publish v0.1.1 and manually confirm Install and restart from installed v0.1.0.
- [x] Publish v0.1.2 and manually confirm Install and restart from installed v0.1.1.
- [x] Publish v0.1.3 and manually confirm Install and restart from installed v0.1.2.

## Validation boundaries

Regular CI runs on main pushes and manual dispatch, without per-PR runs. It checks
formatting, strict all-target/all-feature Clippy, unit/native
regressions, and release compilation, then validates installer/portable packaging and uploads unsigned Windows binaries.
Release tags also sign and verify update metadata.
Manual tests remain essential for live content, desktop composition, recovery,
and real display hardware. Do not equate passing unit tests with full release readiness.

## Optional after release

Windows publisher signing, top docking, and alternative preview policies
are future choices, not required additions to the current core feature set.

## Shared dialog lifecycle cleanup — manually accepted

Automated validation covers shared ownership, completion, input routing, and quit
propagation with private hidden windows. The user accepted group dialogs, replacement,
app exclusions, background editing, eyedropper, and sidebar interaction. The checklist is:

- Create/rename a group and edit members; confirm, cancel, Escape, and X-close.
- Replace a closed window using double-click/Enter, then cancel another selection.
- Open Settings app-exclusion selection and close it repeatedly.
- Open background editing, Apply/Cancel/X-close, and use/cancel the eyedropper.
- After each dialog closes, verify sidebar interaction and window switching still work.

The dialogs retain their current behavior; recovery safeguards are unchanged.

### Edit members name changes — manually accepted

The user accepted renaming through Edit members, validation, and cancellation.
Extended checks remain available below; the user also accepted Ctrl+A in both Edit members and Rename group.

- Rename an existing group in Edit members, save, and reopen it.
- Change its name and membership together, then verify both persist after restarting.
- Try a blank/duplicate name; the editor should stay open with an inline error.
- Change the name and cancel/Escape/X-close; neither name nor membership should change.
- Confirm the separate Rename group command still works.

Native control and model regressions cover writable names, inline validation,
cancellation, atomic name/membership updates, and serialization.
