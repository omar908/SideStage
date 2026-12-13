# App-based UX comparison

> Backend note: WGC comparisons below are historical; current builds use DWM only.


Close the previous prototype normally. Run:

```powershell
.\target\app-ux-comparison\release\stage-manager-prototype.exe
```

No GUI automation has been run. Compare three presentation candidates in one build.
By application / Preview cards is the default. Custom groups stay proof-of-concept.

| View… option | Primary tradeoff |
| --- | --- |
| Preview cards | Larger visual previews, fewer entries visible |
| Compact previews | More entries with a small preview |
| Titles only | Most entries, no thumbnail rendering |

Use a few apps and two or more windows from the same app. For each layout:

1. Find a particular window and activate it. Check icons/counts make app sections
   recognizable and active state/actions remain clear.
2. Minimize a new window: its app section expands and scroll reveals the new card.
   Collapse/expand one app and use Expand all / Collapse all applications.
3. Scroll to the bottom, remove a parked entry, and close another source externally.
   Every row/button must remain reachable and target the correct source. Confirm
   no source geometry or group membership changes merely from choosing a layout.
4. Open Diagnostics and switch WGC if useful. Titles only stops captures and hides
   images; returning to a preview mode restarts visible captures. No pictures should
   overlap app headers, controls, or partially visible card buttons.
5. Toggle All windows / By application and reopen View…: checkmarks/count summary
   reflect the current choices. Custom groups still activate/park as before.
6. Try narrower sidebar widths and your normal display scale. Long titles/counts,
   Remove, and … remain usable. Preview sizes should fit, not resize source apps.

Report preferred layout, which task felt tedious, and any confusing labels.
These are presentation variants, not changes to app-group activation semantics.
