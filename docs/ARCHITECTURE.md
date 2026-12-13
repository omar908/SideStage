# Architecture and recovery

SideStage uses native Win32/GDI and DWM. Windows remain recoverable through a
separate guard and an independent journal. UI preferences, group layouts and
recovery records have different lifetimes; do not combine their storage.

## Modules

- `model`: serializable recovery records and thumbnail geometry.
- `platform`: Win32 identity, placement, monitor enumeration, and DWM wrappers.
- `recovery`: journal, watchdog, startup recovery, and single-instance lifecycle.
- `sidebar`: transactional stage switching and rollback.
- `groups`: membership, application organization, and row geometry.
- `sections`: native section controls.
- `dialogs`: native grouping menus and reviewed workspace selection.
- `ui/group_actions`: retained custom-group proof-of-concept commands.
- `ui/apps_ui`: app tiles, app activation, and single-window actions.
- `appearance`: Windows palette, clear alpha surface, local backing layout, and fallback policy.
- `paint_alpha`: captured clipping regions, buffered opacity, RGBA initialization, and clipped theme-text composition.
- `backdrop`: isolated Windows compositor runtime and reusable localized blur visuals.
- `spatial_model`: monitor mapping, overlap selection, spread placement, request identity.
- `spatial`: modeless native spatial overview and preview lifecycle.
- `parking`: asynchronous minimize-enrollment readiness and timeout policy.
- `dock`: Shell appbar work-area reservation and cleanup.
- `window_events`: native out-of-context minimize/geometry notification source.
- `tracking`: testable enrollment intent, hook ownership, stale-event filtering, refresh retries, and display-topology policy.
- `ui/tracking_ui`: power/display lifecycle adapter, capture refresh, and docking repair.
- `watchdog` / `system_clock`: testable recovery decisions and Windows awake-only time.
- `geometry`: bounded pre-minimize outer bounds, matched by process identity.
- `preview`: shared native DWM thumbnail rendering, without capture workers or CPU frame readback.
- `ui`: native sidebar orchestration and preview panel, replaceable later.
- `controls`: shared native command identifiers.
- `cards`: owned application icons and per-card native removal controls.
- `diagnostics`: independent modeless lab window with its own DPI/font lifecycle.
- `demo`: changing source windows for manual tests.
- `smoke`: isolated desktop recovery experiments.

MIT licensed. A separate project from Clippy-board; no code or settings in that
application are changed by this prototype.

## Recovery foundation

Before changing a source, save its original WINDOWPLACEMENT with an atomic,
flushed journal replacement. Normal removal/stop/exit restores the latest
in-memory working placement and retires the original record only after successful
restoration. Crash/watchdog recovery uses the original on-disk placement. Identify it using its HWND, PID, process creation
time, and a per-session window property, avoiding restoration of a recycled HWND.
The recovery journal stores placement and identity, not window titles, pixels, or
document contents. Saved groups separately persist their display titles and layouts.

A separate copy of the executable waits on the UI process and a heartbeat event.
It restores journaled windows when the UI process exits or stops responding for
about eight seconds. The UI refuses further placement if the guard intervened or
exited. The guard keeps the single-instance object alive until recovery ends.

The journal lives in `%LOCALAPPDATA%\StageManagerPrototype\recovery.json`.
Startup retries pending restoration. If neither process is running:

```powershell
.\target\release\SideStage.exe --recover
```

This is a recovery mechanism, not an absolute guarantee. Killing both processes,
corrupting the journal, a target app refusing Windows requests, privilege changes,
or system failure remain limitations. Failed restore requests retain journal
entries. Accepted asynchronous placement requests may still depend on the target
app responding. Never rely on a thumbnail as the only way to reach important work.

## Full-size parking

Displayed outer bounds are saved separately from Windows normal restore bounds.
Parking unmaximizes the source as needed but requests its full saved width/height
off-screen; activation can re-maximize it. Normal and snapped/stretched sources
return to their displayed rectangle rather than an older unsnapped restore size.
This preserves geometry, not Windows snap-layout membership or snap-assist state.

Parking reserves 256 logical pixels beyond the leftmost edge of the whole virtual desktop (576 physical pixels at 225% scaling). The target uses the higher of source-window and monitor DPI, including DPI-unaware apps, and retains that clearance if off-screen DPI changes. Settled actual bounds are verified asynchronously after enrollment, app/group switches, and explicit parking. Up to three position-only corrections use the actual final width; checks stop within three seconds and a failed regular park restores the source instead of claiming success. Reopening/removing a source or stopping management cancels its pending checks. See [parking clearance manual checks](../tests/liveness/PARKING-CLEARANCE.md).

**Show desktop** is available as a monitor-shaped sidebar button in both preview and icon modes, and in the menu. It parks currently shown managed windows using the normal verified parking action. It saves the current app/custom-group arrangement, clears the current workspace indicator, and preserves membership, manual order, and other groups’ layouts. While everything remains parked, the same button/menu changes to **Return to …** and restores the previous custom group or exact app workspace, including its previous focus when available. Closed/reused windows are skipped safely, and deleted groups are not recreated. Opening another workspace makes the next click show the desktop for that workspace. The return bookmark is session-only; group layouts remain saved as usual. You can also open a group/app tile directly. Unmanaged windows stay untouched; this is separate from Add all windows and does not invoke the Windows Show desktop toggle or minimize-to-remove gesture.

While minimize enrollment is enabled, native foreground, move/size, and top-level
location events retain up to 512 recent eligible on-screen frames. This captures
pre-minimize dimensions that are no longer available from minimized icon bounds.
History contains positions/state and process identity only, no titles or pixels.
Create/destroy notifications clear reused handles; observations are checked against
the journaled process identity before use. Missing history falls back to available
restore geometry. Existing journals without the new frame field remain readable.

Diagnostics shows actual versus saved outer size for the selected source. These
are outer pixels; restored versus maximized chrome/client space can differ. App
constraints or DPI transitions can adjust requested dimensions, so native results
need manual validation. Group behavior is unchanged by this sizing change.


## Maximized activation verification

Managed activation keeps the existing restore path, then briefly verifies the actual maximized visible frame against its current monitor work area. Overflowing frames receive at most two nonactivating, position/size-only corrections within two seconds. Invisible resize borders are preserved; correctly fitted, normal, and snapped windows are not resized by this check. It uses no executable-name exceptions. Checks are canceled when a source is parked, removed, restored down, interactively moved, suspended, or blocked by recovery. The timer exists only while checks are pending. Diagnostics includes the first/latest observation for the most recently checked source. Crash-recovery journal placement remains unchanged. See [maximized activation checks](../tests/liveness/MAXIMIZED-ACTIVATION.md); The user confirmed ChatGPT first activation through app/custom groups and compatibility with other apps and normal/snapped windows.

Opacity clipping is centralized for sidebar, toolbar, overview, Spread, and peek rendering. See the [rendering-path audit and regressions](../tests/liveness/OPACITY-CLIPPING.md).

## Shared policy and actions

- Shared enrollment lives in src/ui/enrollment_ui.rs, with intent/admission policy
  in src/enrollment.rs. Focus, minimize, explicit parking and group creation share
  guard checks, native setup, journal registration and rollback.
- Settings and sidebar controls share typed actions in src/settings_model.rs and
  src/ui/settings_ui.rs. New controls should call these actions rather than repeat effects.
- Built-in system exclusions live in src/window_exclusions.rs. User exclusions live
  in src/app_exclusions.rs and are composed through src/ui/exclusions_ui.rs. Match
  executable identity rather than localized window titles. Exclusion restores
  managed windows through existing recovery cleanup and retains saved group slots.
- Session/window lifetime validation must precede actions. Never use an HWND alone
  as durable identity, remove a journal record before successful restoration, or
  force-terminate source applications.

For user-facing behavior see [the user guide](USER-GUIDE.md). For signed updates
and repository naming compatibility see [release architecture](UPDATES-AND-RELEASES.md).

## Mixed group membership

custom_groups::Group.apps stores persistent executable rules; entries stores exact-window
slots and lifetime-bound layout caches for app-rule instances. Legacy JSON defaults apps
to empty. Native discovery and enrollment stay in ui/app_membership_ui and the existing
enrollment adapter. membership_model and membership_editor share creation/edit selection.

Rule reconciliation runs on enrollment/parking completion and explicit group activation,
not a new discovery timer. Inactive groups keep their own window layouts. Excluded apps
win over group rules. Removing an app member preserves other groups and managed windows;
minimizing a rule instance leaves membership intact. Flyout requests capture their source
group and app-rule identity so switching the overview cannot retarget queued removals.

## Native modal dialogs

`modal_owner::Session` owns the shared message pump and cleanup for group prompts,
replacement selection, membership editing, background editing, and screen sampling.
Owned sessions restore the owner before destroying the dialog; nested sessions
preserve an already-disabled parent. Raw sampling sessions bypass dialog-key routing
and leave owner activation alone. Completion and native destruction wake the pump,
and quit codes propagate after cleanup. Each caller retains its controls, result
validation, and GDI/capture cleanup. Hidden native fixtures cover close/cancel/save,
Escape, nested ownership, early return/unwind, destruction, owner messages, and quit.

## Foreground group routing

Taskbar/Alt+Tab events share the foreground policy and existing stage activation.
The adapter computes current membership from app rules and lifetime-checked exact
slots, then asks focus_flow::History for current-group priority, session MRU, or the
app fallback. Successful group activations and individual gestures update the same
history; automatic routing does not call the membership-adding sidebar gesture.
History is bounded, independent of persisted sidebar order, and cleared by stop/restart.
Managed windows are reconciled even if Windows has already restored them; presented
members in the matching active group do not reapply layouts or activate again.

Foreground routing also distinguishes the automatic focus handoff after minimizing
a shown managed source. MinimizeHandoff records the last-input snapshot when minimize is handled
and distinguishes subsequent input from the unchanged automatic handoff; native event
ordering uses wrapping tick arithmetic, without a timed lockout. It gates foreground routing, not native minimize/parking or membership actions.

A first foreground request for a managed window that is still parking, verifying,
or temporarily ineligible is retained for up to 30 readiness polls at 100 ms.
Retries follow only that same foreground window and cancel on focus change, pause,
or expiry. New-source eligibility keeps its existing ten-poll budget.

## Normal exit versus crash recovery

Recovery journal restoration has an explicit Normal/Recovery intent. Session fallback
and guard stop use the normal hidden-window policy; unexpected death/watchdog recovery
and startup/manual recovery use original placements. All paths share journal retirement
and error retention. Already hidden on-screen sources receive no placement message;
hidden parked sources recover on-screen geometry without being shown. App-owned
cloaking counts as hidden; shell/virtual-desktop cloaking does not.

## DWM-only previews

The capture backend selector, worker, frame buffers, and capture repaint timers were
removed. Saved legacy backend fields are ignored by the preferences decoder and omitted
on a later settings write; groups, layouts, exclusions, and other settings retain their
values. Icon rail hides thumbnail layouts. Hover peek and flyout/Spread still create
on-demand DWM previews. Windows composition/blur dependencies remain required independently
of the removed capture feature.

## Stable packaged application identity

`app_identity` owns canonical matching and validation for app tiles, membership rules, foreground routing, and user exclusions. Native process queries obtain the package full name and install root; Windows derives the package family, and the relative executable distinguishes separate programs inside a package. Ordinary desktop processes fall back to their full executable path. Legacy paths under drive-root WindowsApps or Program Files/WindowsApps use the same Windows package-name API, including versions no longer installed. Preferences migrate these keys and merge duplicate package rules at load; native window lifetime markers and recovery journals remain unchanged. No launch or automatic placeholder replacement is implied by app identity.

Windows reference: [package identity overview](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/package-identity-overview). Package family omits version and architecture while retaining package name and publisher.
