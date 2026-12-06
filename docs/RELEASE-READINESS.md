# Release readiness

This is the current status checklist. The original prototype plan and local
performance results remain historical evidence, not current acceptance claims.

## Release status

- v0.1.0 was published successfully and installed by the user.
- Installer, manual update checks, and automatic-check opt-out were manually accepted.
- v0.1.1 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.0 to v0.1.1 and reported success. This confirms the first real
  two-version update; it does not claim offline/failure-path or every OS scenario.
- v0.1.2 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.1 to v0.1.2 and reported success.
- The selected product name is **SideStage**, a Windows window manager inspired by
  macOS Stage Manager. The user supplied the final charcoal/mint window-stack SVG.

## App exclusions (released in v0.1.2)

The user manually tested app exclusions, preserved saved-group placeholders, and
allowing apps again in Settings, and reported success.
These changes are included in published v0.1.2.
See [app-exclusion checks](../tests/liveness/APP-EXCLUSIONS.md) for the extended checklist.

## Current branch: mixed group membership

All windows app rules and specific-window members can be mixed in one group.
The user manually accepted All windows/Specific windows behavior, X-close, the
inclusion summary, and top-right flyout actions. Extended lifecycle checks remain
available in the manual checklist. See [manual checks](../tests/liveness/GROUP-APP-MEMBERSHIP.md).
Version 0.1.3 is prepared for this feature. Tag only after merging the PR;
publishing and the v0.1.2 → v0.1.3 update test remain pending.

## Implemented

- Native Win32/GDI sidebar with DWM previews; WGC remains an experimental comparison.
- DPI-aware off-screen parking, app grouping, shared-window custom groups with
  independent saved layouts, manual ordering, and explicit closed-window replacement.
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
- Reopened apps are new windows: closed custom-group slots require explicit replacement.
- GitHub-hosted releases and authenticated in-app updates are published. The real
  v0.1.0 → v0.1.1 and v0.1.1 → v0.1.2 install/restart flows were manually accepted;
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

## Validation boundaries

CI currently runs formatting, strict all-target/all-feature Clippy, unit/native
regressions, and release compilation, then validates installer/portable packaging and uploads unsigned Windows binaries.
Release tags also sign and verify update metadata.
Manual tests remain essential for live content, desktop composition, recovery,
and real display hardware. Do not equate passing unit tests with full release readiness.

## Optional after release

Windows publisher signing, top docking, and alternative preview policies
are future choices, not required additions to the current core feature set.

The user confirmed All windows/Specific windows behavior and the corrected editor
X-close. The user also tested the All windows inclusion summary and top-right flyout actions
and reported success.
