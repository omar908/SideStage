# User app exclusions

The user manually tested app exclusions, saved group placeholders, and allowing
apps again in Settings, and reported success. The checklist below remains available
for extended regression testing; this acceptance does not claim every failure case.
Use disposable windows; keep Restore all available.

1. Stage two windows of the same app plus another app. Include a window in two
   custom groups with different layouts. Right-click a window in its flyout/list:
   Stop managing this window is distinct from Exclude this app and Close window.
2. Cancel Exclude this app: nothing changes. Confirm it: both app windows return
   to their latest visible layout and leave the app tile, without closing. Other
   apps stay managed. Custom groups retain disabled App excluded slots and layouts.
3. Focus/minimize the excluded app, use Add all on an empty sidebar, and restart
   with Collect open windows on launch enabled. Excluded windows stay untouched
   by SideStage's collection. Other eligible windows still enroll normally.
4. Open custom groups containing excluded slots: only non-excluded members open.
   Excluded slots cannot open/peek/park/close/replace; removing membership still works.
5. Settings → Advanced → Excluded apps shows names and executable paths. Select one
   or several checkboxes and Allow selected apps. Cancel preserves the rules.
   Allowing does not immediately move windows. Focus/minimize later can enroll them;
   reopening a saved group restores its layout for the same surviving window.
6. Restart after exclusion and after allowing: choices persist. Different installed
   copies with the same executable filename remain independent. All browser profiles
   sharing a single executable path are excluded together. Versioned executable paths
   may need a new rule after an app update moves its executable.
7. Built-in system exclusions (LockApp/SearchHost/etc.) are not editable user rules.
8. Park this window keeps management and memberships; Stop managing this window
   restores it and removes all memberships; Close window asks the app to close.
9. If persistence/restoration fails, report the error rather than claiming success.
   A failed restore retains its preview and recovery journal; use Restore all or
   allow the app again before retrying. Never delete a recovery journal to fix this.

Automated coverage: exact/case/separator executable identity, separate installations,
invalid rules, serialization and real preference-store round-trip/default migration,
Settings command/focus routing, hidden native flyout guards for excluded placeholders,
and existing restore-failure/recovery regressions. Real desktop behavior remains manual.
