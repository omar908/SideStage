# Docked sidebar and minimize enrollment: manual checks

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally. Run:

```powershell
.\target\docked-sidebar\release\stage-manager-prototype.exe
```

No GUI automation has been run for this feature. Validate these everyday paths:

1. The sidebar reserves the left edge, stays above normal apps, and does not take
   focus when hovered. Maximize a normal app: it fits beside the sidebar. Check
   full-screen separately: it may cover the sidebar, deliberately.
2. Minimize an ordinary restored app. It appears as a parked card without being
   activated. Click it, resize/move it, then minimize again: no duplicate card,
   latest layout returns. Repeat with a maximized source; activation maximizes it
   beside the sidebar rather than leaving it minimized.
3. Minimize two different apps, switch cards, and verify the previous managed
   active window parks. Focusing an unrelated app alone must not enroll/park it.
4. Add/minimize at least 8–12 windows. Wheel and scrollbar reach every card;
   thumbnails/titles stay out of header controls. Cards retain their size and
   click targets remain correct after scrolling, removal, and window closure.
5. Pause enrollment, minimize an unmanaged app: Windows minimizes it normally.
   Resume: only subsequent minimize events enroll windows. Already minimized apps
   stay untouched. Test a protected/elevated app: it must remain accessible via
   Windows even when enrollment is rejected. System/tool windows stay excluded.
6. Remove a card, Restore all / stop, and close: latest layouts survive. Stop
   clears the list, pauses enrollment, and releases reserved screen space.
   Subsequent minimizes behave normally until Resume. Maximize an app after Stop:
   it uses the full available work area again. Check no shifted restored layout.
7. Open Diagnostics and switch backend to WGC and scroll: capture borders/sessions exist only for
   visible cards; scrolling back restarts counters. Capture errors appear in Diagnostics for the selected card.
   Switch to DWM: no WGC sessions remain. Source placements must not change.
8. Minimize the sidebar itself: reservation is released and enrollment pauses.
   Restore it and Resume to dock/enroll again. Ctrl+Alt+F11 raises only the panel.
9. In Diagnostics, Minimize followed by Apply experiment should stay minimized instead
   of being immediately auto-parked. Normal minimize enrollment resumes for later
   user actions after the short suppression interval.

Follow up with disposable-source crash recovery and mixed-monitor tests when
ready: original recovery layouts, reserved-space cleanup, width/display changes,
and compatibility with Windows taskbar positions. The journal capacity is 128;
excess enrollment should leave the source's normal minimize action alone.

Record app name, restored/maximized state, action, resulting focus/placement,
card/scroll behavior, errors, and whether work-area reservation was released.
