# Focus enrollment and external activation

Manual checks (not yet executed by automation):

- With enrollment running, focus a new eligible window. It joins its app tile without moving, changing size, or parking existing visible windows. Minimize it: the existing parking flow works.
- Park an app with several windows, switch to another workspace, then select a parked member through Alt+Tab and the taskbar. Its app opens through the sidebar's Open app action; the requested member receives focus and the prior workspace parks. Repeat in both directions; no activation loop or repeated jumping should occur.
- Focus two already visible members of a custom group through Alt+Tab/taskbar. Membership and custom/app layouts stay unchanged. Focus a new external app: it enrolls under its app, without implicitly joining the custom group.
- Pause enrollment. Focus new and parked windows: Stage Manager must not enroll or switch apps on their behalf. Resume and repeat. Repeat after sleep/wake once laptop sleep testing is available.
- Rapidly Alt+Tab through multiple apps. Only the current foreground event should act; stale events must not steal focus back.
- Minimize and immediately switch elsewhere. Initial normalization/parking must not reopen the app. Test normal sidebar app opening and individual Open only: programmatic focus must not expand an Open only action into Open app.
- Open Stage Manager menus, flyouts, Diagnostics, and the color editor, and use the Windows desktop/taskbar. These must not enroll as apps. Other virtual-desktop/cloaked windows remain excluded.
- Verify Remove, Restore all/stop, and emergency recovery still restore layouts. After Stop, focus enrollment stays stopped until explicit Resume. A future focus can re-enroll a removed window while enrollment is running.

Regression coverage: pure foreground policy tests exercise new enrollment, parked app activation, presented-member no-op, paused/stale/ineligible/minimized/in-flight suppression. Native decoding tests preserve event type, HWND and wrapped timestamps. Existing shared sidebar/group/recovery tests continue to cover the reused activation, enrollment safety, placement and recovery paths. Native shell focus timing still needs this manual checklist.

## First-focus readiness

Launch a new Notepad or Explorer window and leave it focused, without switching away. It should enroll on that first focus, allowing up to one second for title/visibility initialization. Launch a window and immediately switch away: its deferred event must not enroll or reactivate it. Pause enrollment during the readiness delay: it must cancel. Readiness retries are bounded to ten 100ms checks of the original foreground event, with original timestamp validation; excluded windows never bypass eligibility checks.
