# Cleaner cards and separate diagnostics: manual checks

Close the previous prototype normally. Run:

```powershell
.\target\sidebar-cards\release\stage-manager-prototype.exe
```

No GUI automation has been run. Existing non-GUI policy tests remain applicable.

1. Startup shows the docked sidebar, with no diagnostics window visible. The
   header retains manual Add/Refresh, Pause/Resume, Stop, and Diagnostics. The
   former backend/placement/metrics controls no longer consume sidebar space.
2. Enroll several apps, including two windows of the same app. Each card has an
   app icon (or generic fallback), window title, app name/state, and Remove.
   Switch cards: only the current managed active card is highlighted and says
   Active. Rename a source window/document: visible title updates within a second.
3. Remove a parked card directly: that exact source restores without activating
   another card first. The current active source stays active and is not parked.
   Remove an active card: it stays open with its latest layout. Try after scrolling
   and after another source closes; card removal must never target a neighbor.
4. Scroll with wheel and thumb: card titles, icons, thumbnails, and native Remove
   buttons stay out of the fixed header. A button partially outside the viewport
   is hidden until fully visible. Removing/clamping the last card works.
5. Open Diagnostics. Change backend and placement modes using the existing source
   selection; counters/errors/CPU/memory appear there. Switch cards while the
   window is open: selected-source context updates. No extra source moves occur
   simply from opening, resizing, moving, or closing Diagnostics.
6. Close Diagnostics with X and Escape, reopen it, and confirm control selections
   persist. Closing it never exits Stage Manager or restores parked sources.
   Check Tab navigation and button activation in both windows, including native
   per-card Remove buttons. Repeat open/close without accumulating windows.
7. Resize Diagnostics and move it to another DPI monitor if available. Its controls
   and font scale independently of the sidebar. Sidebar width changes and scroll
   clipping remain correct. Long titles/status strings should not cover buttons.
8. Stop and normal exit still preserve latest layouts and release reserved space;
   minimize enrollment/Pause/Resume still work. Close Stage Manager with Diagnostics
   open: both windows close and managed sources return. Old recovery guarantees
   remain separate manual checks, not a claim made by this UI-only validation.
