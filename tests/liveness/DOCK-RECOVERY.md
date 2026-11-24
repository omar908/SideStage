# Sidebar reservation recovery

Status: implemented; manual testing pending.

The sidebar listens for Windows Explorer's TaskbarCreated broadcast and re-registers its appbar before placing the dock again. While a dock exists, a five-second check verifies that the monitor work area still excludes the reserved strip. A missing reservation triggers the same re-registration path. Resizing, full-screen-app notification, minimized sidebar, and benchmark mode suppress the periodic repair. Stop/exit leaves docking released. Recovery guard failures do not silently resume management.

Menu → Repair sidebar docking is an explicit recovery action for a still-active dock. It does not modify custom groups, membership, app layout snapshots, or recovery journal placements.

Manual checks:

1. With normal docking enabled, maximize an application beside the sidebar. Use Repair sidebar docking; the reserved space should remain intact and the sidebar controls/groups should still work.
2. Repeat on Left/Right and icon/preview modes, with auto-hide enabled/disabled. Hidden mode must retain its configured reserved strip.
3. If the reservation disappears again after a stall, allow five seconds for repair, then try the explicit menu action. Note whether the source windows stayed managed and any Diagnostics status.
4. Optionally restart Windows Explorer through Task Manager and confirm automatic re-registration once its taskbar returns. No source/group should be removed or relaunched.
5. Stop management: periodic checks and repair must not silently restart enrollment or reserve new space. Normal Resume should restore docking.

Automated checks cover lost reservation detection for both sides, one-pixel and wider strips, negative monitor origins, and stable shell-message registration. Tests do not register real appbars or alter desktop work areas.
