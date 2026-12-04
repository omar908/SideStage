# Native preview experiment — historical plan and development log

This document preserves the original experiment and chronological implementation
notes. Earlier exclusions, test counts, proposed interactions, and pending checks
describe their stage of development; they are not a current feature checklist.
See [Release readiness](RELEASE-READINESS.md) for current scope and remaining work.
The sidebar now supports startup collection, app/custom groups, Settings, and a
topmost appbar, superseding the original experimental restrictions below.

## Decision to make

Can Windows-composited live previews coexist with unobtrusive, recoverable window
placement at acceptable idle and active overhead? Choose the rendering/UI toolkit
after this experiment. The lab uses Win32 controls/GDI and DWM directly, through
windows-sys. This does not commit the product to hand-written Win32 UI.

## Acceptance targets

- Every tested placement restores after exit/crash/watchdog intervention.
- Journal write or guard startup failure prevents window mutation.
- Reused/closed source identities are not restored as unrelated windows.
- Empty-panel CPU target: below 0.1% of one core averaged over at least 60 s;
  preliminary 15 s samples are useful but not conclusive.
- App + guard working-set target: below 30 MiB in the empty panel. Working sets
  can count shared pages twice; record private bytes too for a product benchmark.
- Live-preview results and whole-system DWM/GPU costs are measured, not assumed.
- No global keyboard hook, focus on hover, always-on-top window, or desktop
  rearrangement on startup. Ctrl+Alt+F12 is an explicitly registered rescue hotkey.

## Manual matrix

Record source app, Windows build, GPU, display resolution/scaling, mode, whether
the preview changes, source behavior, recovery, CPU, memory, and DWM/GPU change.

| Dimension | Cases |
| --- | --- |
| Sources | Demo counters; browser download/video; terminal output; Explorer copy |
| Mode | Visible baseline; off-screen; minimized; hidden |
| Displays | Single; secondary left/above primary; mixed scaling; unplug/reconnect |
| Scaling | 100%, 125%, 150%, 200%, 225% where available |
| Lifecycle | Restore button; rescue hotkey; close UI; kill UI only; UI stalls |
| Load | Empty panel; one changing preview; four; sources alone without panel |
| Exceptions | Maximized, protected video, elevated app, source closed while tracked |

Use unsaved-work-free test windows first. Expected limitations must be recorded,
not solved by granting administrator privileges or weakening recovery.

## Results

Automated recovery and local baseline results are recorded in
`docs/LOCAL-RESULTS.md`. Browser/Explorer liveness findings are recorded in `LIVENESS-REPORT.md`;
additional qualitative terminal findings are recorded there; controlled terminal
and real mixed-monitor hardware testing remain incomplete. CI does not claim to validate a live interactive desktop.

## References

- [DWM thumbnails](https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw)
- [DwmRegisterThumbnail](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmregisterthumbnail)
- [SetWindowPlacement](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowplacement)

The prototype intentionally leaves out automatic app grouping/staging, animation,
virtual-desktop support, tray/settings polish, and update distribution.

## Working direction after manual exploration

Use **DWM with off-screen parking** for the next sidebar prototype. Keep source
windows restored while parked; minimizing/hiding are comparison experiments, not
the normal sidebar action. VS Code and a standalone terminal stayed live when
covered, overlapping, and off-screen; tested browsers did not. Task Manager stayed
live when covered; its fully off-screen case remains unverified. See the latest
manual findings in [LIVENESS-REPORT.md](LIVENESS-REPORT.md).

Keep **WGC as a selectable experimental comparison backend**. DWM naturally kept
the last image in tested stale cases, so a separate snapshot mechanism is not
needed for this prototype. Universal liveness is not promised. Discuss sidebar
interaction before implementation; recovery remains foundational. The UI toolkit
and production parking geometry remain undecided.

## Earlier proposed preview policies (deferred)

Manual testing confirmed that minimizing a source directly through Windows can
stop its thumbnail updating. This is a source-window rendering limitation;
changing the cadence of DWM property updates does not make the source redraw.

Proposed product policies, not implemented yet:

- Live: DWM-composited previews when the source continues drawing.
- Snapshots: a separate capture/cache backend for periodic or event-triggered
  refreshes; retain the last successful frame and label stale/unavailable output.
- Icons only: no thumbnail capture/rendering for the lowest preview overhead.

A frozen last-frame option can share the snapshot cache. Never restore/focus a
minimized source automatically just to refresh its preview. Stored frames should
remain in memory by default. Measure capture CPU/GPU cost before adopting an
interval, and evaluate capture behavior per source/app state. No universal live
preview guarantee for minimized apps is made.

Remove selected is implemented now: restoration must succeed before releasing
the thumbnail, freeing one of the four slots. A regression test checks failure
retention, successful removal, selection clamping, and slot reuse.

## Next decision gates (priority order)

The current measurements justify continuing the native/DWM approach. They do not
select a final UI toolkit or prove live previews across source-window states.
The working baseline is now DWM/off-screen parking with WGC for comparison.
Separate Snapshots, Frozen, and Icons-only policies remain deferred ideas.

| Priority | Experiment | Evidence needed / decision informed |
| --- | --- | --- |
| 1 | Real source liveness: browser progress/video, terminal, Explorer copy; visible vs off-screen vs hidden vs minimized | Record changing/stale/blank and whether background work continues. Determines whether off-screen DWM can be the default live path and where fallback is required. |
| 2 | Real-window recovery and interference: remove/re-add after four slots, Restore all, rescue shortcut, close, kill UI only; manual move/minimize; source closes | Verify original placement/state returns and other windows/focus/Alt+Tab/taskbar behavior remain usable. Determines whether the current placement strategy is acceptable. |
| 3 | Multiple monitors: 225% and a different scale, negative origins, panel/source moves, disconnect/reconnect; sleep/resume | Verify usable panel sizing, thumbnail aspect, reachable restored windows, and safe handling of topology changes. Determines DPI/recovery requirements. |
| 4 | Whole-system cost: same sources alone, then one/four previews; repeat longer samples | Record panel + guard, DWM and source CPU/GPU, private memory, and power/battery observations. The current short active sample excludes most rendering cost. |
| 5 | Composition spike after gates 1–4: native thumbnail with overlaid label/close button, clipping, hover, resize and simple transition | Establish which effects DWM can compose acceptably and what renderer integration is required. Then compare candidate native UI toolkits against this concrete constraint. |

Use disposable sources for termination tests and stop only the main prototype,
leaving its guard alive. Avoid expanding this into a polished settings/theme UI
or automatic staging before the evidence above is recorded.

We can discuss broad architectural options now. A toolkit decision should wait
for the liveness/placement results and composition spike. If reliable off-screen
liveness fails for representative apps, use the available WGC comparison backend for further discovery
rather than assuming any toolkit or refresh timer will solve it.

## Liveness gate outcome

See [LIVENESS-REPORT.md](LIVENESS-REPORT.md): the browser sources froze fully
off-screen, while Explorer only partially updated. The WGC comparison and later manual terminal findings are now recorded in that
report. They support the working DWM/off-screen direction, with app-dependent
liveness rather than a universal live-preview promise.
Keep the toolkit decision open; no preview-policy implementation is added here.

## Sidebar flow implementation

The prototype now implements explicit Add and park, single-click activation with
automatic parking of the previous managed source, removal without closing the
source, and Restore all / stop. No foreground monitoring or unmanaged-window
parking is added. Original recovery records remain intact across activation.
DWM remains default and WGC remains available for comparison. The native panel
is movable/resizable and can be raised with Ctrl+Alt+F11 when covered.

See [manual sidebar checks](../tests/liveness/SIDEBAR-FLOW.md). Unit-tested
switching policy covers successful switching, parking failure, and activation
rollback including rollback failure. Native placement/focus, mixed-DPI behavior,
and recovery after this new flow require manual validation.

### Working layout versus recovery baseline

Normal removal, Restore all / stop, and normal exit preserve the latest working
position, size, and show state. Capture the active source immediately before these
actions; parked sources use their most recent pre-parking placement. The original
on-disk recovery baseline is not overwritten by working-layout changes. It remains
the fallback for crashes/watchdog intervention. Retire an entry only after normal
restoration succeeds; failed normal restores remain available for retry/recovery.
The registered restore-all shortcut follows the normal stop path.

### Manual sidebar acceptance feedback

The user confirmed that managed-window switching works, including retaining
working position/size changes, and that removal, Restore all / stop, and normal
exit preserve the latest layout. These are qualitative manual acceptance results;
crash/watchdog recovery after the new flow and mixed-monitor/DPI validation remain
separate checks. Nine unit tests, formatting, Clippy, and release compilation
passed before this manual feedback.

## Docked everyday-use flow (implemented, manual validation pending)

The next prototype iteration docks a topmost sidebar using the Shell appbar API,
reserves work area beside normal maximized apps, and provides a fixed-card scroll
list with a shared 128-window UI/recovery capacity. WGC remains experimental and
is started only for visible cards. DWM thumbnails are clipped/hidden at viewport
bounds. An out-of-context minimize notification hook enrolls eligible newly
minimized windows while enabled; ordinary focus changes do not enroll windows.
Pause disables enrollment; Restore all / stop also clears cards and releases
reserved space. Startup enables enrollment. No existing minimized windows are
collected. This supersedes the earlier no-always-on-top/no-work-area-reservation
prototype target; the final UI toolkit is still undecided.

Original recovery layouts stay journaled; normal exit/removal/stop keeps latest
working layouts. New records retain a screen-coordinate normal rectangle to
account for changing appbar workspace offsets. Automatically enrolled minimized
windows infer their pre-minimize normal/maximized state from placement flags.
See [manual checks](../tests/liveness/DOCKED-SIDEBAR.md). No native desktop
acceptance results or updated power measurements are claimed for this iteration.

References: [Windows appbars](https://learn.microsoft.com/en-us/windows/win32/shell/application-desktop-toolbars),
[SetWinEventHook](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook).

### Docked sidebar manual acceptance feedback

The user confirmed that the sidebar stays visible, minimizing apps enrolls them,
and scrolling works beyond four entries. They also confirmed that maximized
windows fit beside the reserved sidebar instead of covering it. These are
qualitative everyday-use observations. Eleven unit tests, formatting, Clippy,
and release compilation passed before this feedback. Extended lifecycle,
multiple-monitor, and resource validation remain separate work.

## Cleaner sidebar presentation (implemented, manual validation pending)

Diagnostics now lives in a separate modeless native window, opened by a sidebar
button. Backend/placement controls, monitor selection, metrics, and selected-source
capture status reuse the existing command handlers. Closing/Escape hides this
window without stopping management. It owns its DPI/font state separately.

Cards cache copied application icons, display window title and app/state on
separate lines, and identify the active managed source with text and system
highlight colors. Visible titles refresh at the existing one-second cadence.
Each card has a native Remove button routed by its actual child-window identity,
so parked cards can be removed without first activating them. Button clipping
uses the same scroll viewport as thumbnails. No capture/parking policy changes
are intended. See [manual UI checks](../tests/liveness/CARDS-DIAGNOSTICS.md).

### Diagnostics/cards manual acceptance and follow-up

The user confirmed that the separate diagnostics window, updated cards, and
per-card removal work correctly. Eleven existing non-GUI tests, formatting,
Clippy, and release compilation passed before this manual acceptance.

New observation: enrolling a window through Minimize can initially show what
appears to be the minimizing view or stale output. Activating the source and
switching away then produces the expected live preview. Animation timing or
asynchronous normalization/parking is a hypothesis, not a confirmed cause.
Compare first enrollment against later parking before choosing a fix; do not
assume universal browser liveness can be restored.

Next discussion includes explicit user-created groups/stages of windows. Group
creation, activation/parking, focus, removal, minimizing a member, and partial
failures need an agreed interaction before implementation. No grouping code is
included in this change.

## Initial minimize-enrollment preview sequencing

Code inspection found that initial enrollment queues asynchronous restoration and
movement immediately together, and configures a thumbnail before completion. It
also reads initial bounds while the source can still be minimized. These are
plausible contributors to the observed transition/stale preview, not a confirmed
runtime root cause.

The new path journals first, queues restoration without activation, confirms
normal visible geometry on successive 100 ms timer observations, then parks and
confirms off-screen geometry before rebuilding the renderer. Pending cards hide
transient thumbnails. No sleep, global animation changes, focus forcing, or
automatic foreground cycling is used. A three-second timeout attempts latest-
layout restoration and reports failure. Explicit activation/diagnostic actions
cancel pending parking; removing/stopping/exiting also takes precedence.

Two new non-GUI tests cover readiness ordering, unsettled/minimized observations,
and bounded timeout. They do not prove native frame freshness. See
[manual regression checks](../tests/liveness/MINIMIZE-PREVIEW.md). Group membership
and minimize semantics remain under discussion; no grouping implementation is
part of this preview fix.

### Initial minimize-preview manual acceptance

The user confirmed that the preview now works on the first minimize without
activating and switching the source first. This is qualitative manual acceptance
for their tested setup, not a universal source-liveness guarantee. Thirteen unit
tests, formatting, Clippy, and release compilation passed before this feedback.
App-based organization and custom group behavior remain a design discussion.

## App organization and custom stages (implemented, native validation pending)

App buckets are view-only. Explicit custom groups own exclusive membership and
use multi-window transitions: park the previous shown set, restore members, then
focus one remembered member. Failure attempts rollback and tracks partial state.
Minimize remains per-window; Park group is explicit. Group data is session-only.

Reviewed Group open windows enrolls eligible visible non-minimized desktop
windows without moving them. Snapshot identities are revalidated. Popup/prompt
loops hold no App borrow, allowing recovery timers to continue. Original recovery
records remain independent, and existing restored-size parking is unchanged.
See [manual checks](../tests/liveness/GROUPING.md). Tests cover membership, app/view
separation, pruning, stage rollback, existing-layout preservation, and invalid
focus safety. Native acceptance and full-size maximized parking remain pending.

### Grouping manual acceptance

The user confirmed grouping works in their manual testing. Nineteen non-GUI tests,
formatting, Clippy, and release compilation passed before this feedback. Custom
group creation remains tedious and is a proof of concept; app-based organization
is the recommended next UX refinement. A reported edge-resize/snap layout mismatch
and full-size parked rendering need separate geometry work. No native snap-state
preservation or full-size parking guarantee is claimed by this grouping commit.

## Full-size parking and displayed-frame restoration (manual validation pending)

After grouping acceptance, geometry work separates displayed outer frames from
Windows normal restore rectangles. Normal/snap restoration uses displayed bounds;
maximization retains its native normal rectangle. Parking requests displayed width
and height, including pre-minimize geometry cached from native window events.
History is bounded to 512 entries, excludes off-screen/icon bounds, and checks
process identity. Create/destroy events retire old observations. Missing history
fallback and app/DPI constraints remain limitations. Native snap-layout membership
is not restored. See [manual checks](../tests/liveness/FULL-SIZE-PARKING.md).

Twenty-one unit tests, including displayed-vs-normal frame selection and cached
identity matching, passed before manual testing. App-based organization remains
the recommended next UX refinement; custom group creation stays proof-of-concept.

### Sizing manual acceptance

The user confirmed the sizing changes work in local manual testing. No detailed
per-app or monitor matrix was supplied; this is qualitative acceptance only.

## App-based UX comparison iteration (manual validation pending)

By application is now the startup view, with icons/counts on app sections. A
non-modal View menu compares Preview cards, Compact previews, and Titles only in
one executable, plus Expand/Collapse all applications. Density is presentation
only; sources and custom group behavior stay unchanged. Titles only hides DWM
thumbnails and closes WGC sessions, while retaining native window actions.
Scroll bounds now use actual row/section heights instead of an obsolete fixed
220-pixel-per-window assumption. Row tests verify identical membership and
contiguous geometry across variants. See [manual comparison](../tests/liveness/APP-UX-COMPARISON.md).

### App-based layout manual acceptance

The user confirmed the app-based layouts work locally. Twenty-two tests,
formatting, Clippy, and release compilation passed before this feedback.

Next UX discussion: a lean group representation with click-to-activate-all and
a right-click miniature desktop showing member placement and individual selection.
The user prefers a spatial overview over a stacked top-preview representation.
This would change app-section activation semantics; scope, overlap handling,
monitor representation, and menu access need agreement before implementation.
No spatial overview or changed app activation behavior is included in this commit.

## App-only tiles and spatial overview (manual acceptance passed)

The user selected compact app tiles with click-to-restore-all, a right-click
spatial selector, per-window minimize, and a single-window opening option. Custom
group controls are hidden for this iteration; their code remains proof of concept.
App activation is now behavioral, superseding the prior organization-only app view.

Tiles/overview use saved desktop coordinates, physical monitor bounds, and the
selected preview backend. Hover raises a preview only; Spread separates members
inside monitor frames without moving actual windows. Last-used/hover order is an
approximation, not native z-order reconstruction. The model covers negative monitor
origins and spread hit-testing; real multi-monitor validation is pending.

Open only restores/focuses one member alongside the existing shown workspace;
it does not park siblings/other apps or permanently detach membership. Per-member
Park/Remove live in the overview context menu. UI requests carry per-enrollment
tokens so stale menus cannot target a recycled/re-enrolled handle. Captures are
released on overview hide, and pending enrollment does not display transient
previews. Manual Add and advanced controls move to Diagnostics. No GUI automation
was run. See [usage checklist](../tests/liveness/APP-SPATIAL.md).

Manual acceptance: the user tested app tiles and the spatial overview and
reported that everything works. Real multiple-monitor hardware validation
remains pending.

## Overview selection refinement (manual acceptance passed)

Open only is the primary toolbar/default action and preview click behavior. Open app remains explicit. A stable, scrollable title list makes fully overlapped members selectable without changing desktop placement; selection synchronizes the raised preview and selected title/icon. List rows support keyboard selection and the existing per-window context actions. At narrow widths the list moves below the spatial view. Icons are owned copies, reused across updates and released with their entries. The user tested the overview refinements successfully. A subsequent Spread ordering fix assigns grid slots by enrollment identity independently of hover/focus draw order; its regression test passes, with native confirmation pending.

## Native visual polish (manual acceptance pending)

Shared appearance support follows the Windows app color preference and high-contrast colors. The sidebar/overview request the documented DWM transient backdrop; content panels, labels, controls, and previews remain opaque through buffered alpha painting. Borders are quieter; active/selected/focused elements keep clear highlights. Diagnostics follows the palette with a solid surface. No whole-window layering, opacity fade, new capture backend, or additional frame timer is introduced.

Transparency off, energy saver, remote sessions, unsupported compositor attributes, or failed buffered painting fall back to solid surfaces. Theme, accessibility, compositor, system-color, and registered energy-saver notifications refresh the appearance; no preference polling is added. Fallback gating has a unit test; native glass/rendering, live theme changes, and high-contrast acceptance await user testing. See tests/liveness/NATIVE-VISUAL.md.

## Shell-panel presentation (manual acceptance passed)

The sidebar now uses a borderless topmost tool-window/appbar style, with no taskbar/Alt+Tab entry or caption buttons. Right-edge width resizing and the reserved work area remain. The small Menu and blank-space context menu reuse existing Pause/Resume, Diagnostics, Restore all/stop, and safe Restore all/exit commands without holding App borrows during native popup loops. Ctrl+Alt+F11/F12 and journal/watchdog recovery remain available. Overview and Diagnostics retain their modeless window chrome in this iteration.

Tile backgrounds and monitor planes use premultiplied translucent tint rather than opaque cards; titles use documented composited theme text. Source previews retain opaque alpha. Native control/list surfaces and small icon badges stay opaque. Unsupported, high-contrast, transparency-off, and energy-saver paths remain solid. The shell-style invariants have a regression test; native desktop/show-desktop, resizing, scrolling, theme, and capture behavior await manual testing.

Manual acceptance: the user tested the shell panel and reported that everything works. Automated validation passed 31 tests, Clippy with warnings denied, formatting, and the release build. Individual high-contrast, remote-session, and multiple-monitor configurations remain unverified unless separately recorded.

## Direct sidebar window selection (manual acceptance passed)

Sidebar preview clicks reuse the identity-checked Open only path. App headers/icons and empty tile space retain whole-app activation; right-click still opens the spatial overview. Hover stores source handle plus enrollment token, paints a two-pixel outline, and shows the window title in the compact top header. It never raises previews, moves sources, adds capture timers, or changes the tile geometry. Hover is cleared on leaving/child controls and refreshed after scrolling/layout changes using the current pointer.

Hit-testing respects tile/canvas/viewport clipping and front-to-back draw order. DWM thumbnail registration now matches the entire scene order, refreshed only on membership/readiness/focus-order/backend changes, so older focus changes cannot leave a different native order from hit testing. If order registration fails, that app has no clickable preview until rebuilt. WGC retains its GDI paint order. Tests cover overlap, header/empty-space behavior, and scrolled/clipped pixels; existing single-window tests verify other windows are not parked. See tests/liveness/SIDEBAR-CLICKS.md for native acceptance.

Manual acceptance: the user tested individual sidebar preview clicks and hover behavior and reported that everything works. All 34 automated tests, Clippy with warnings denied, formatting, and the release build passed.

## Anchored spatial flyout (manual acceptance passed)

The app overview is now a borderless, owned topmost tool window positioned beside the app tile. Physical-pixel placement prefers the right side, uses the left when that fits better, reduces its dimensions to available space, and clamps to the selected monitor work area. Existing narrow-width layout/list/action behavior remains. It follows visible tile geometry on sidebar updates and hides when its anchor leaves the viewport. Four placement tests cover screen edges, negative origins, 225%-style sizes, constrained work areas, and the no-side-space fallback.

Escape/Close hide the flyout. Native deactivation handles clicks into other applications; message routing also dismisses clicks outside within this process without consuming the click. Child controls/list clicks are exempt. Per-window native context menus suppress deactivation dismissal while tracking and recheck foreground after closing, preserving token-checked actions. Hiding releases preview renderers; no source movement/restoration or global mouse hook is added. Diagnostics retains its normal window. Native acceptance is pending; see tests/liveness/OVERVIEW-FLYOUT.md.

The user tested the flyout flow successfully, but reported that the window-title list appeared blank and the bottom icon was unclear. The list is retained for overlapping/similar windows; its data population and rename lifecycle pass a hidden-window regression test. Rows now paint explicitly with opaque alpha and redraw after parent buffering. The redundant footer icon and its cached icon resources are removed; the selected title/actions remain. Core flyout manual acceptance is recorded; the new visual list fix awaits confirmation.

The user confirmed the window-list rendering fix works.

## Collapsible list and direct row activation (manual acceptance passed)

Hide list / Show list replaces the redundant Close button; Escape and outside-click dismissal remain. Hiding the list returns the side column (wide layout) or lower list region (narrow layout) to the spatial canvas. List visibility persists during the process lifetime, with no new disk settings. Native WM_SETREDRAW can restore child visibility, so collapse is reapplied after title updates; hidden list surfaces are also excluded from background painting. Keyboard focus uses Open only when the list is hidden.

Clicking a name opens only that member through the existing token-checked action path. A native list subclass snapshots handle/token at press and checks the same actual row at release, after native capture/selection handling. Blank space, scroll-bar interaction, canceled/dragged presses, and right-click menus do not trigger opening. Keyboard arrows still select without activation, preserving Open app/Enter workflows. Hidden-window regressions cover reclaimed canvas space, collapsed rename updates, and real row bounds. Native click/keyboard/visual acceptance remains pending.

Manual acceptance: the user tested the collapsible list and single-click window names and reported that everything works. All 41 tests, Clippy with warnings denied, formatting, and the release build passed. Hover-to-highlight names and further background transparency are the next proposed UX refinements, not included in this commit.

## Name hover and lighter glass (manual acceptance passed)

Name hover selects/highlights the actual row and matching preview without queuing an action or moving keyboard focus. Actual-layout previews may come forward inside the flyout to expose the selected member; Spread grid slots remain stable. A click confirms through the existing token-checked Open only path. Mouse-wheel scrolling refreshes the hover target beneath a stationary pointer.

The extra app-drawn tint is reduced from 32/255 to 12/255; Windows still supplies its blurred material. The flyout toolbar padding/footer and unselected list backgrounds no longer require solid panels. The footer is an owner-drawn static label with composited text, and unselected rows use composited glyph alpha; selected rows, source preview imagery, and small sidebar icon badges remain opaque. High-contrast, transparency-off, unsupported, and energy-saver paths remain solid. New regressions verify non-confirming/focus-preserving hover and visible opaque row text in a memory bitmap. Native appearance remains pending user acceptance.

Manual acceptance: the user tested name hover and lighter glass and reported that everything works. All 43 tests, Clippy with warnings denied, formatting, and the release build passed. The user requests discussion of a clear/unblurred background with localized backing for readability and consistent inactive appearance; this is a new rendering refinement, not implemented in this commit.

## Clear background and localized blur (manual acceptance passed)

The tested sidebar branch was fast-forward merged and pushed to main at 57fa951; new work is on codex/clear-background. Whole-window Acrylic is replaced by alpha-enabled, non-layered HWNDs with no activation-dependent app palette policy. Empty surfaces remain transparent/unblurred. Explicit label/action backings use compositor host-backdrop sampling plus a 3-pixel Gaussian effect and a light readability tint. Previews and glyphs retain their opacity; click handling/window recovery are unchanged.

Windows.UI.Composition is isolated in src/backdrop.rs and src/backdrop/effect.rs. The UI-thread compositor/dispatcher is shared; each window owns its target and reusable backing visuals. Invalid/duplicate/contained backing rectangles are removed without expanding the blur into clear areas. Unchanged backing geometry performs no visual-tree updates. No new frame timer, screenshot capture, readback, global input hook, or forced-active-window behavior is introduced.

Unsupported transparency/accessibility/power paths remain solid. If the local compositor effect fails, the clear surface uses tinted readability backings and Diagnostics reports the fallback. Tests cover effect interop/invalid indices, explicit backing areas, opaque text pixels, native HWND input styles/hit testing, and existing source actions. These do not substitute for native visual acceptance: focused/inactive behavior, DWM thumbnail composition, clear-area clicks, local blur quality, resource use, and recovery remain on the manual checklist.

Manual acceptance: the user verified clear backgrounds, DWM previews, transparent-area clicks, and consistency when inactive. All 46 tests, Clippy with warnings denied, formatting, and the release build passed. Proposed next refinement: move Menu left, add a right-side Show desktop action that reuses native Shell behavior and existing minimize enrollment, and use a subtle whole-flyout compositor blur while preserving the clear sidebar. These proposals are not implemented in this commit; native toggle/parking interaction requires testing.

## Guarded Show desktop and distinct flyout blur (core behavior manually accepted)

Menu moves left, native Show desktop sits right, and counts/hover titles get a second header row for minimum-width readability. The Shell action is gated on an empty manager, active healthy enrollment, no queued minimize events, and at least one eligible non-minimized window. A pure state gate blocks in-flight and delayed-event repeats; while entries exist it does nothing. Explicit Pause/Resume rearms a successful request that produced no enrollment; failures allow retry. COM runs with App unborrowed so its modal pumping does not discard minimize events. No synthetic shortcut, per-source resize operation, or reverse toggle is added.

The flyout requests one full-client compositor blur backing, with stable extent across partial repaint; contained backing regions reuse that visual. Sidebar empty areas retain the accepted clear presentation. Tests verify the pending/managed/paused/no-window gate and failure behavior; Shell activation and Explorer sizing are deliberately left for manual testing in tests/liveness/SHOW-DESKTOP.md.

Manual acceptance: the user tested Show desktop, rapid clicks, and Explorer sizing successfully; the flyout background blur also looks good. All 49 tests, Clippy, formatting, and release build passed. The reported unblurred text/list backgrounds and the requested shorter button label are the next follow-up fix.

## Flyout child-control blur continuity and clearer action label (manual acceptance passed)

The accepted desktop action is relabeled Add all windows; its native Shell call and gate remain unchanged. The empty-state hint uses the same label. Native child controls clipped the foreground compositor tree, leaving clear gaps behind names and footer text. The flyout now has a separate disabled/no-activate tool-window peer immediately below it, owned by the sidebar, which renders the full blur. The original foreground HWND remains clear with no local material; it still owns native controls, text, DWM previews, and hit testing. The peer follows geometry, hides on all existing dismiss paths, and is destroyed with the flyout. There are no new timers/capture loops or global input hooks.

Tests check hidden peer alignment/lifecycle and non-interactive styles in addition to existing text, input, collection, and source-action regressions. Visual blur continuity, no orphaned background after dismissal, and DWM/keyboard compatibility await manual testing.

Manual acceptance: the user confirmed blur behind names and footer works, with no leftover background after dismissal. All 51 tests, Clippy with warnings denied, formatting, and the release build passed.
