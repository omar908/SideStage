# Real-application liveness checklist

Current builds use DWM only. WGC-specific steps in the historical checklists below
are archived experiments and should be skipped; the remaining DWM/window behavior
checks still apply. See the [removal rationale](../../docs/DEVELOPMENT.md#preview-rendering).


Use disposable data only. Source modes are tested independently: restore before
switching modes. Never restore/focus a hidden or minimized source while observing
its thumbnail; that would change the experiment. Record at least two observations
5–10 seconds apart and compare the source after restoring it.

Sources:
- Browser local streaming-transfer progress.
- Browser real HTML video playback (locally generated, muted looping clip).
- Explorer copy progress using a generated test folder and unique destinations.
- Terminal output: manual only; desktop automation skill prohibits terminal UI automation.

For each source: visible baseline, off-screen, minimized through prototype,
manually minimized through Windows, hidden. Record source identity, mode,
changing/stale/blank thumbnail, observed values/timestamps, whether underlying
work continued, and restoration outcome. Keep unknowns distinct from failures.

The optional browser fixtures require Node.js; the Rust app itself does not.
The browser fixture server binds only 127.0.0.1:43178. From the repo, run:

```powershell
node tests/liveness/browser-fixture.cjs
```
 Open /transfer and /video in
separate disposable browser windows; the video button generates a short local
WebM before playing it. No remote assets, permissions, or personal data needed.
Telemetry under target/liveness-data records only fixture counters, video time,
and visibility, to distinguish paused work from a stale thumbnail.

The panel now uses a normal taskbar/Alt+Tab window in all builds. The historical
automation-window feature is a compatibility no-op. Ctrl+Alt+F11 restores only the
panel for exploration; Ctrl+Alt+F12 restores managed source windows. The original
liveness matrix used the feature before normal app-window styling became default.

## Explorer workload

Run `node tests/liveness/generate-copy-fixture.cjs` from the repo. It generates
60,000 disposable 4-KiB files and prints the source and a unique empty temporary
destination. It refuses to overwrite an existing CopySource. Use Explorer to copy
only that folder. No shell copy substitute is used for the actual UI trial.

Use a separate empty destination for repeats. Do not overwrite earlier test data
or copy any personal files. Let the copy finish where practical. To restore a
manually minimized copy dialog, use a non-input restore/activation action; Escape
can request cancellation of the copy. Samples interrupted by completion are
inconclusive and should be repeated earlier in a fresh copy.

The completed observations and limitations are in docs/LIVENESS-REPORT.md. CSV
timestamps are UTC recording times, not precise per-frame observation timestamps.
