# App and window membership

The user manually accepted All windows/Specific windows behavior, corrected X-close,
the All windows summary, and top-right flyout actions. The extended checklist below
remains available; acceptance does not claim every hardware or failure scenario.
Exit the installed copy normally before testing.

1. Open two Explorer windows and a second app. New group (+) opens an app list and
   All windows / Specific windows controls. Keep one app as All windows and select
   only one window from the other. Save; opening the group restores exactly that mix.
2. Edit members uses the same editor. Existing groups default to Specific windows.
   Cancel/X/Escape must leave membership unchanged. Tab, arrow keys, Space, Enter,
   and changing app selection must not lose checks or accidentally close the dialog.
3. Add a new window to an app with an All windows rule. Focus/minimize enrollment
   includes it in matching groups. Windows of other apps remain separate. Pausing
   enrollment still pauses automatic discovery; opening a group is an explicit action.
4. Minimize a rule member: it parks but remains included. Minimize a specific member
   of the active group: only that exact membership is removed, as before.
5. Arrange the same app's windows differently in two groups. Switch between them,
   create another window, and verify each group retains existing saved layouts.
   New windows use their current positions. App tile layouts remain independent.
6. Close every window of an app-rule member: its app slot says Not running. Opening
   the group does not launch the app. Reopen it yourself, then focus a window or
   open the group: new windows are included without replacing old identities by title.
7. App × and Remove app from this group remove the rule and its group caches;
   windows remain managed in app tiles and other groups. To exclude just a subset,
   use Edit members → Specific windows and uncheck unwanted windows.
8. Exclude an app globally: group rules retain App excluded placeholders. Neither
   group activation nor future enrollment bypasses the exclusion. Allow it again
   through Settings and open the group to collect eligible windows.
9. Restart normally: app rules, specific slots, order and layouts persist. A closed
   specific window retains Replace; an app-rule slot never uses Replace. Check an
   older existing group and a group containing no currently running rule apps.
10. Open Edit members from the top-right of a custom-group flyout. All windows
    should show an inclusion summary instead of a disabled checklist. Close with X, Cancel,
    Escape and Save, then reopen from different groups; the sidebar must remain
    clickable. Help must scroll at minimum size and colors should follow Windows.
11. Test minimum window size/high DPI, resizing, long titles, native keyboard access,
    flyout/Spread, left/right docking and hover peek. Rules do not create a hover
    peek for unavailable app slots. Restore all and normal exit still restore sources.

Automated checks cover legacy migration, mixed serialization/real-store persistence,
selection conversion, independent layouts, future-window inclusion, minimize policy,
removed/stale rules, exact-slot identity collisions, hidden native editor control
routing, and flyout group/rule context. Interactive composition remains manual.
