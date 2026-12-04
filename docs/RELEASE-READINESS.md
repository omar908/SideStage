# Release readiness

This is the current status checklist. The original prototype plan and local
performance results remain historical evidence, not current acceptance claims.

## Implemented

- Native Win32/GDI sidebar with DWM previews; WGC remains an experimental comparison.
- DPI-aware off-screen parking, app grouping, shared-window custom groups with
  independent saved layouts, manual ordering, and explicit closed-window replacement.
- Preview and icon-rail layouts, left/right docking, auto-hide, hover peek, spatial
  overview, scrollable Spread, and full-title tooltips.
- Native Settings with immediate saving, per-setting resets, background editing,
  persisted preferences, and shared sidebar actions.
- Focus/minimize enrollment, taskbar/Alt+Tab reconciliation, system-window exclusions,
  sleep/wake tracking refresh, and appbar reservation repair.
- Default-on startup collection with opt-out, managed Show desktop/Return, and
  recovery guard, journal, emergency restore, and single-instance protection.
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
- No installer, release publishing, launch-at-sign-in, or automatic updater yet.
  Startup collection does not register the application to run at sign-in.
- The executable remains unsigned. Product name, app icon, and release metadata
  still need a release decision.

## Before a first public release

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
- [ ] Choose release name/version/icon, distribution format, and signing approach.
- [ ] Add tagged release publishing and installation/removal/recovery instructions.

## Validation boundaries

CI currently runs formatting, strict all-target/all-feature Clippy, unit/native
regressions, and release compilation, then uploads an unsigned executable.
Manual tests remain essential for live content, desktop composition, recovery,
and real display hardware. Do not equate passing unit tests with full release readiness.

## Optional after release

Launch-at-sign-in, update delivery, top docking, and alternative preview policies
are future choices, not required additions to the current core feature set.
