# First versus repeated maximized activation

## Finding and scope

The user reports ChatGPT alone exceeds the sidebar and taskbar on first activation,
but restore-down/maximize or opening the same group again fixes it. This is not
a confirmed diagnosis of ChatGPT internals.

Code inspection found that placement is queued with WPF_ASYNCWINDOWPLACEMENT,
whereas the immediate focus refresh reads IsZoomed synchronously. That refresh
can see the pre-restore state on first activation. Repeated activation observes
a settled source. App-specific maximization/resize handling remains a possible
contributor. No executable-specific rules were introduced.

The shared Session show/focus path now verifies maximized bounds after activation.
DWM visible bounds exclude invisible borders; a visible frame extending outside
the current monitor work area receives a position/size-only asynchronous correction.
Attempts are bounded to two over two seconds, with a short settling observation
window. Normal/snapped sources and correct maximized frames are left alone.
The check cannot force an unresponsive or noncompliant app to accept its bounds.

## Manual procedure

Exit the old prototype normally, then launch the new build.

1. Maximize ChatGPT, switch to another managed app, then open its app tile once.
   Check both sidebar and taskbar edges without clicking the tile again.
2. Open the same tile again and compare. Repeat with a custom group containing
   ChatGPT, including when another member receives focus.
3. Repeat with a correctly behaving maximized app, and with normal and snapped
   ChatGPT windows. Their chosen layouts should remain intact.
4. Repeat left/right docking, auto-hide on/off, sidebar resizing, and laptop scaling.
5. Quickly switch away again, minimize, restore down, move, or remove the source
   while an activation check might still be pending. It must not be pulled back.
6. Confirm Restore all/normal exit and emergency restore preserve their existing
   behavior; original crash recovery must remain independent of working layouts.

If it still fails, open Diagnostics and record the activation line (first and
latest bounds, work area, DPI, and result), plus whether the app/custom group
was opened for the first or second time. The line describes the most recently
polled source; testing an app tile containing only ChatGPT makes it unambiguous.
No diagnostic file or window-content capture is added.

## Regression coverage

- Initially nonmaximized async restore, correct repeated activation, delayed overflow.
- Native frame margins, left/right reservations, negative monitor origins, tolerance.
- User restore/move cancellation, bounded retries, and timeout.
- An invisible native fixture verifies frame changes preserve maximized state,
  normal placement, and foreground focus without showing a test window.

Manual acceptance: the user confirmed ChatGPT first activation works through both app and custom groups, with other apps and normal/snapped windows still behaving correctly. Thin black strips around Menu and + All were reported again and require a separate rendering follow-up. Broader real display validation remains pending.
