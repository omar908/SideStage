# Grouping: manual acceptance

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the old prototype. Run target/grouping/release/stage-manager-prototype.exe.
No desktop automation has been run. Use disposable windows first.

1. Enroll several windows, including two from one app. Switch All windows / By
   application. Collapse/expand changes the view without moving sources. Custom
   members occur only under their group. Scroll/header/card buttons stay aligned.
2. Card … / right-click: New group, Move to group, Ungroup. Create two groups,
   rename, test duplicate/blank/long names, and cancel dialogs without mutations.
3. Activate a two-member group. Both restore; last-used member gets focus. Click
   each member and resize/move both: focus changes without geometry resets. Switch
   groups/standalone cards: previous shown members park and latest layouts return.
4. Minimize one member: only it parks, membership stays, others remain shown.
   Activate group restores all. Park group parks all; unmanaged apps stay alone.
   Verify first-minimize preview still works. Remove one member keeps others managed.
5. Group …: Ungroup all keeps windows managed and unmoved. Restore/remove group
   restores sources without closing them. Empty group Activate/Park is disabled.
6. Groups… → Group open windows…: review selected eligible desktop windows, exclude
   some, name and confirm. No rearrangement or automatic source activation. Only
   selected existing memberships change; canceled selection changes nothing.
7. Keep a menu/prompt open beyond ten seconds: no guard intervention. Close or
   minimize a candidate during review: identity/state validation rejects it safely.
8. Stop/exit preserves all shown layouts, including non-focused members. Groups
   are session-only and cleared on Stop/exit. Original crash/watchdog recovery is
   a separate manual check. Closed members retire safely; remaining group activates.
9. Check WGC/collapse/scroll: only visible previews capture, as before. Test group
   failure rollback using disposable unresponsive sources when convenient.

Full-size parking now requests displayed outer dimensions; see FULL-SIZE-PARKING.md.
