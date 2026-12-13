# Release readiness

This is the current status checklist. The original prototype plan and local
performance results remain historical evidence, not current acceptance claims.

## Release status

- v0.1.7 was published with tray-safe normal exit. The user confirmed that exiting
  SideStage after ChatGPT closes to the tray works and other parked windows restore
  correctly, then successfully tested Install and restart from v0.1.6 to v0.1.7.

- v0.1.6 was published with app-hidden/close-to-tray cleanup. The user
  accepted ChatGPT X-close, opening its saved group without resurrecting it, and
  reopening from its tray icon. The user also confirmed the
  v0.1.5 → v0.1.6 installed upgrade succeeded. An exit-only tray reappearance was
  subsequently reported; its fix is prepared for v0.1.7 and manually accepted below.

- v0.1.5 was published with session-only recent-group foreground routing.
  The user accepted taskbar/Alt+Tab first-selection behavior and confirmed minimizing
  does not switch groups on December 8, 2026. v0.1.5 was published and the user
  completed Install and restart from v0.1.4. A ChatGPT X-close/tray lifecycle issue
  was reported afterwards; its fix is prepared for v0.1.6 and manually accepted below.

- v0.1.0 was published successfully and installed by the user.
- Installer, manual update checks, and automatic-check opt-out were manually accepted.
- v0.1.1 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.0 to v0.1.1 and reported success. This confirms the first real
  two-version update; it does not claim offline/failure-path or every OS scenario.
- v0.1.2 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.1 to v0.1.2 and reported success.
- v0.1.3 was published successfully. The user manually tested **Install and restart**
  from installed v0.1.2 to v0.1.3 and reported success.
- v0.1.4 was published successfully after PR #19 merged. On December 7, 2026,
  the user manually tested **Install and restart** from installed v0.1.3 to v0.1.4
  and reported success.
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

- Native Win32/GDI sidebar with DWM previews. WGC has been removed on this branch.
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
  v0.1.0 → v0.1.1, v0.1.1 → v0.1.2, v0.1.2 → v0.1.3, and
  v0.1.3 → v0.1.4 install/restart flows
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
- [x] Publish v0.1.4 and manually confirm Install and restart from installed v0.1.3.

## When to update this document

Update this checklist in the feature/version PR before merging: describe the release
contents, automated results, manual acceptance already obtained, and remaining checks.
Record publication and the installed-version upgrade result only after they happen,
in a follow-up documentation PR or the next work branch. Pending checks remain pending;
a successful normal upgrade does not establish offline/interrupted-update behavior.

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

## Shared dialog lifecycle cleanup (released in v0.1.4) — manually accepted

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

## Recent-group routing (v0.1.5) — core flow manually accepted

On December 8, 2026, the user accepted first-selection routing through both taskbar
and Alt+Tab and confirmed that minimizing still does not switch groups. This records
the reported core flow; the extended checklist below is retained for further validation.

Automated regressions cover current-group priority, competing app/custom recency,
removed/deleted membership, session reset, bounded history, and exact-window lifetimes
versus All-windows rules. Existing stale-event, paused-tracking, and enrollment policy
regressions remain in place.

- Open a custom group containing an editor, switch to another app group, then select
  the editor through the taskbar/Alt+Tab: return to the custom group and focus the editor.
- While already in a matching app/custom group, select another member and stay there.
- Use two custom groups containing the same window; verify the most recently used wins
  when the current group does not contain it.
- Explicitly open that window's app group, switch elsewhere, and select it again:
  the app group should now win over older custom history.
- With Specific windows, another window of the same app must not claim that exact slot;
  with All windows, another eligible managed app window can return to that group.
- Remove membership/delete the previous group; verify routing skips it. Replace a closed
  exact slot and verify only the replacement can match it.
- Restart SideStage or use Restore all/stop and resume: old routing history is cleared.
- Confirm excluded apps stay untouched, paused tracking does not switch groups, manual
  sidebar ordering remains unchanged, and normal sidebar gestures still work.

Local validation passed: 304 tests, strict all-target/all-feature Clippy, formatting,
release compilation, and installer/portable packaging.

Release validation: the user completed Install and restart from v0.1.4 to v0.1.5.
The subsequently reported ChatGPT close-to-tray issue is tracked separately below.

### Minimize foreground handoff — manually accepted

Minimizing a shown managed window can give another source foreground without a
new taskbar/Alt+Tab request. A timestamp-based input guard suppresses that automatic
handoff until newer input; no fixed cooldown is used. Regression tests cover repeated
handoffs, subsequent input, stale events, tick wraparound, and unavailable input data.

- Minimize one and then the final window in an app group: do not switch groups.
- Immediately click another taskbar window or use Alt+Tab: normal recent-group routing works.
- Repeat in custom groups and verify per-window minimize membership behavior remains intact.

### First-selection readiness — manually accepted

Managed foreground selections now retry temporary parking/eligibility states instead
of dropping the request. Retries are bounded and cancel on focus change or pause.
The minimize guard compares the last-input snapshot captured at minimize, avoiding
cross-timestamp ordering assumptions for the first new input. Automated regressions
cover first-event retry, cancellation/expiry, and differing input/event tick values.

- Immediately after switching groups or minimizing, select a parked member once
  through the taskbar and repeat with Alt+Tab; no second selection should be needed.
- Repeat after leaving windows settled for several seconds.
- Minimize without selecting another window: no automatic group switch.
- While a selection is settling, focus a different window or pause tracking; the old
  request must not pull focus back later.

## App-hidden window cleanup (v0.1.6) — core flow manually accepted

The user manually accepted ChatGPT closing to the tray, opening its saved group
without bringing back the hidden window, and reopening it from the tray. The
extended checklist below remains available; this does not claim every item was tested.

Normal cleanup restores working placement while keeping app-hidden windows hidden,
retires their recovery record only after successful cleanup, and preserves saved
custom-group markers/layouts. Activation rejects hidden sources even before periodic
cleanup. Minimized and parked sources remain visible to Win32 and stay managed.
Original crash/watchdog recovery behavior remains unchanged.

- Close ChatGPT using its X button; if it goes to the tray, its live preview should
  disappear and opening a saved group must not resurrect the hidden window.
- Reopen ChatGPT from its own tray icon; verify interaction and normal enrollment.
- Repeat with app and custom groups, then close SideStage normally while ChatGPT is
  tray-hidden: it should remain hidden.
- Confirm ordinary minimize/parking and restoration still work in other apps.

Read-only diagnostics: run tests/liveness/window-state.ps1 with ProcessName ChatGPT
to inspect visibility, enabled/hung state, native class, owner/popup, and recovery
membership. It does not collect window titles or change windows/processes.

## Tray-safe normal exit (v0.1.7) — manually accepted

The user manually accepted exiting SideStage after closing ChatGPT to the tray
and confirmed other parked windows restore correctly. The extended checklist remains
available below; this records the reported checks, not every possible exit scenario.

Local validation includes 309 passing tests, strict all-target/all-feature Clippy,
formatting, release compilation, and installer/portable packaging.

Session fallback and explicit guard stop now share the normal restoration policy.
Unexpected process death, watchdog intervention, and startup/manual recovery retain
the original recovery policy. App-hidden on-screen sources receive no placement
messages during normal cleanup; hidden off-screen sources regain recoverable geometry
without being shown. App-owned cloaking is recognized separately from shell/virtual-
desktop cloaking, which remains managed.

Automated regressions cover normal final journal cleanup and repeated guard passes,
no placement messages for on-screen hidden windows, hidden off-screen recovery, and
app-versus-shell cloaking.

- X-close ChatGPT to the tray, wait several seconds, and exit SideStage normally.
  ChatGPT must remain in the tray without a new ghost taskbar window.
- Repeat with immediate SideStage exit after ChatGPT closes.
- Reopen ChatGPT from its tray icon after SideStage exits; verify interaction.
- Check normal exit with other parked/minimized windows and app/custom groups.

## Layout performance measurements — December 11, 2026

Completed controlled DWM/WGC preview-versus-icon trials, idle and sixteen-window
DWM checks, and repeated layout switching. User files were unchanged and all fixtures
closed. Default DWM GPU savings were not measurable above the observed noise; WGC
capture CPU/GPU activity fell clearly in icon mode. WGC handle growth during repeated
switching remains an open follow-up, with no production fix claimed.

See [results and limitations](PERFORMANCE-2026-12-11.md) and the
[repeatable scripts](../tests/performance/README.md). These results do not complete
real-app, battery, mixed-DPI, or long-soak validation.

## DWM-only cleanup — awaiting manual acceptance

Removed WGC workers, CPU frame readback, backend controls, capture timers, and capture-
only Windows bindings. Historical comparison results remain archived. Legacy WGC/DWM
preferences load without resetting groups, layout, exclusions, or other settings; new
saves omit the obsolete field. Benchmark tools now exercise DWM only.

- Check sidebar previews, icon rail, hover peek, flyout, Spread and scrolling.
- Confirm Preview backend is absent in Settings and Diagnostics.
- Load an existing configuration formerly set to WGC; verify groups/layout/settings
  remain intact and DWM previews work, then change a setting and restart.
- Verify icon rail with hover peek disabled still supports app/group clicks and flyout.

Integrated/low-end GPU and Celeron-class performance remain unmeasured; icon rail and
optional hover peek are retained. Do not generalize the RTX desktop measurements.

## Stable package identity — pending manual acceptance

Local validation: 321 tests pass; strict all-target/all-feature Clippy, formatting, release build, and packaging checks pass.

- Packaged app rules/exclusions use package family plus relative executable across updates; ordinary desktop copies stay distinct.
- Existing preferences migrate in memory and on the next changed settings save; window lifetime markers, saved geometry, and recovery journals are preserved.
- Pending: edit an existing group, choose All windows for ChatGPT, activate it, check exclusions/allow-again, and restart. Specific closed slots should still require Replace closed window.

## v0.1.8 — pre-release acceptance

Manual testing accepted DWM-only rendering and stable package identities. Local validation passed 321 tests, strict Clippy, formatting, release build, and packaging. Publication and Install and restart from v0.1.7 remain pending until merge and tag.

## v0.1.9 - fullscreen pause acceptance

Fullscreen pause defaults to On for new or missing preferences; explicitly saved Off choices remain Off. Reset restores On. It hides the sidebar and overlays, releases desktop reservation and DWM preview resources, and pauses automatic actions while a fullscreen app is foreground on the sidebar monitor. Groups, parked windows, saved geometry, and recovery safeguards remain resident. Maximized windows are excluded.

Accepted checks on the user's game: foreground fills the monitor; sidebar hides; reserved sidebar space is released; both fullscreen-paused and preview-resources-released indicators are set. Two short resource samples recorded roughly 1 MiB lower SideStage memory when paused; CPU and attributed GPU counters read zero in both samples, so no substantial performance improvement or zero-usage claim is established. DWM-wide changes cannot be attributed solely to SideStage.

Local validation: 329 automated tests pass, plus a separately run interactive DWM test verifying 100 unregister/recreate cycles. Ownership tests cover 500 cycles, idempotent release/resume, and failed recreation/retry. Strict Clippy, formatting, release build, and packaging also pass with the final default and v0.1.9 version.

Broader game, display-scaling, sleep/wake and overlay combinations remain useful compatibility coverage. Publication and Install and restart from v0.1.8 are pending until this PR merges and v0.1.9 is tagged. v0.1.8 was tagged on its already-merged commit separately.

## Preference backup and failed-load protection - pending manual acceptance

Branch: codex/preferences-recovery. Back up original bytes before migration and before changed settings replace a valid file; preserve unreadable files when possible. Retain eight managed snapshots per category, deduplicate identical content, and leave unrelated files alone. Failed loads disable saving for that session. External file changes and backup failures block replacement. Recovery journals are never accessed by backup code.

Regression coverage: malformed JSON, future schema, invalid values, exact pre-migration bytes/unknown fields/groups, failed backups, external edits, corrected-file restart, normal-save backup and bounded rotation with migration-copy preservation. Local group-recovery investigation found no intact earlier snapshot in SideStage configuration files, smoke-test/sandbox copies or this chat's accessible tool traces. Windows shadow-copy enumeration was unavailable. Current preferences were preserved separately; no reconstructed groups were written into the user's profile.

Local validation: 335 automated tests, strict Clippy, formatting, release build and packaging pass. The unchanged interactive DWM lifecycle test remains separately runnable. Manual backup creation/restart acceptance is pending.

## v0.1.10 - preference protection acceptance

Manual testing accepted backup creation and settings persistence after restart. Auto-hide uses the shared save path; backup content is deduplicated, so returning to an already backed-up state need not add a file. A dedicated regression test checks that both On/Off states persist and retain distinct snapshots without duplicate copies.

Publication and Install and restart from v0.1.9 remain pending until merge and tagging. Lost PC groups have not been recovered; these safeguards protect subsequent settings and do not reconstruct missing data.

Final v0.1.10 validation: 336 automated tests, strict Clippy, formatting, release build and packaging pass. Manual backup/restart acceptance is complete.
