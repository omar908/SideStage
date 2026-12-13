# Layout performance measurements

Run on an idle Windows desktop after exiting SideStage normally. The scripts create
and close only disposable fixture windows. They do not load/save user preferences,
collect existing windows, register startup, or check for updates. Recovery files and
completion markers go into fresh directories under `target/performance`.

```powershell
cargo build --release --locked
.\tests\performance\measure-layouts.ps1
node tests/performance/summarize.cjs target/performance/<run-directory>
.\tests\performance\cycle-layouts.ps1
```

The main suite measures a sources-only baseline, idle sidebar, paired DWM
previews and icons in ABBA order (four windows), then DWM with sixteen windows.
Each case warms up for eight seconds and samples for 24 seconds. Sources request
updates every 66 ms. All sources belong to one fixture application, remain on the
desktop, and are not real applications parked off-screen. Panel visibility is checked. Actual sampling cadence is recorded.
The toggle script switches layouts nine times, then waits another eight seconds.

Outputs include raw samples, per-case summaries, renderer status, executable hash,
hardware/power-plan context, and saved-user-file hashes. CPU is reported as percent
of one core; divide by the recorded logical processor count for a nominal whole-CPU
percentage. Memory sums SideStage plus its guard; working sets can double-count
shared pages. Source-app resource usage is recorded separately.

GPU counters use the busiest engine for each process, summed for SideStage and its
guard; this is not additive whole-board utilization. The system counter is the
busiest engine across all processes/adapters. DWM and Windows graphics-process
(`csrss`) counters provide context rather than exclusive attribution to previews.
Do not interpret absent attribution or rounded zero as proof of no graphics work.

For optional NVIDIA board readings, sample in another terminal while the suite runs:

```powershell
nvidia-smi --query-gpu=timestamp,utilization.gpu,power.draw,clocks.gr,clocks.mem,memory.used --format=csv,noheader,nounits --loop=1 --filename=<run-directory>/nvidia-board.csv
```

Stop the sampler after the suite. The summarizer joins complete CSV rows to each
case's steady-state interval using the recorded host timezone offset. Incomplete
or absent readings are not zero. Whole-board power is not application power or a
battery-life estimate.

The old report includes historical WGC cases, supported by the preserved measured
binary only. WGC is no longer available in the current app or benchmark runner.

Results and limitations: [December 11, 2026 report](../../docs/PERFORMANCE-2026-12-11.md).
