# Layout performance — December 11, 2026

Historical comparison: WGC was subsequently removed. Current scripts are DWM-only;
the measured binary preserved with the raw results supports the original WGC trials.

Icon-only mode stops preview work, but the measurable benefit depends on the backend.
**Default DWM was already very light; this run did not establish a meaningful GPU
reduction. Experimental WGC showed a clear reduction in capture CPU/GPU activity.**

## Test context

- Development build based on v0.1.7, with fixture-only benchmark instrumentation.
- Intel Core i7-12700K, 20 logical processors; RTX 5060 Ti, driver 32.0.16.1088.
- 3440 × 1440 desktop; Windows High performance power plan.
- Four changing GDI source windows, 66 ms requested updates; eight-second warm-up,
  24-second sampling; two trials per layout/backend in ABBA order.
- Additional sources-only/idle cases, sixteen-window DWM cases, and repeated toggling.
- No enrollment, startup collection, update checks, preference writes, or user-window
  movement. All fixtures closed normally. Preference/recovery file hashes matched
  before/after the suite and the toggle checks.
- Raw results: `target/performance/20261211-005604/` (not committed). This contains
  samples, context, renderer status, board counters, integrity checks, and the measured
  binary. SHA-256: `7172A8663AE0B66B38711D93F38AB14E684839CEFCA23DA0CFC888DDF957EF17`.

## Main measurements

Means across the paired four-window trials; SideStage plus its recovery guard.
CPU 100% here means one logical core, not the whole CPU. Working set is the sum of
both processes and can include shared pages. Private memory is committed private bytes.

| Backend/layout | CPU, one-core % | Nominal whole-CPU % | Working set MiB | Private MiB | App GPU engine counter % |
| --- | ---: | ---: | ---: | ---: | ---: |
| DWM previews | 0.218 | 0.011 | 29.17 | 6.36 | 0.000 reported |
| DWM icons | 0.093 | 0.005 | 27.74 | 4.95 | 0.000 reported |
| WGC previews | 12.659 | 0.633 | 79.08 | 101.82 | 2.726 |
| WGC icons | 0.638 | 0.032 | 27.78 | 5.02 | 0.000 reported |

The idle sidebar averaged 0.569% of one core (0.028% nominal total CPU) and 31.51 MiB
working set. Small DWM CPU differences overlap run-to-run variation: preview trials
ranged 0.061–0.374% of one core, versus 0.062–0.124% for icons. Do not treat these as
a precise percentage saving. WGC's much larger difference repeated in both trials.

DWM hides its thumbnail registrations in icon mode; it does not unregister every
thumbnail or stop the source applications. WGC drops the active capture sessions.
The WGC status records confirmed changing frames in preview trials and no active
capture in icon trials. Source processes remained active and their CPU was recorded
separately; hiding previews does not stop the applications' own work.

## Board GPU and larger-window checks

Windows did not attribute measurable GPU activity to the DWM app in these trials.
The busiest system-engine averages were 5.12% for DWM previews versus 5.30% for icons,
including background activity: no demonstrated saving. DWM-only readings were also
zero, while `csrss` carried graphics activity; per-process attribution is incomplete.

NVIDIA board sampling began during DWM repeat B, so earlier board data is absent,
not zero. Both WGC layout pairs were sampled: approximately 7.3% board utilization /
9.2 W with previews versus 4.0% / 6.7 W with icons. This corroborates the WGC direction
on this machine, but includes the entire GPU and background applications.

With sixteen DWM source windows, SideStage plus guard averaged about 0.065% of one
core in both layouts, with 29.24 MiB working set for previews versus 27.83 MiB for
icons. Board utilization was 6.54% versus 6.79%, and power 7.70 W versus 7.43 W:
again, no clear DWM GPU benefit. Most additional work was in the source/Windows
rendering processes, not SideStage. This is one app with sixteen windows, not sixteen
independent applications or an off-screen real-app workload.

## Repeated switching: follow-up finding

DWM app handle counts remained approximately 225 throughout nine layout switches
(226 after settling). Its memory remained stable over this short test.

WGC capture threads dropped from about 78 to 10 when switching to icons, and final
status showed no active capture. Memory also settled substantially: app-only private
bytes fell from about 60 MiB just after the final switch to 14 MiB after another eight
seconds. Warm icon mode need not match a fresh icon-only process because caches remain.

However, two independent WGC runs showed icon-phase handle counts of
327 → 337 → 347 → 357 → 367, remaining about 369 after settling. Preview phases also
increased about ten handles per round trip. This is reproducible **suspected WGC handle
leakage**, not proof of the allocating component or unbounded long-term growth. It
warrants a separate capture-lifetime investigation. No production fix was folded
into these measurements.

## Limits and next steps

These are short desktop fixture measurements, not battery tests, a profiler trace,
or guarantees for browsers/video/games, other GPUs, DPI settings, or many app groups.
Some fixtures overlap each other and sidebar exposure differs between layouts;
source CPU varied, so the sources-only baseline is not subtracted as a fixed cost.
Background processes and the measurement collector remained active. NVIDIA and
Windows engine percentages are different metrics and should not be added together.
Zero counters do not prove zero GPU work; VRAM and source-app rendering can remain
allocated even when thumbnails are hidden. The initial smoke/aborted validation run
is excluded from the results above.

Keep DWM as the default. Investigate the WGC handle growth before promoting that
backend, and consider suppressing its unused sidebar repaint timer in icon mode.
Representative parked-app workloads, longer soak tests, and battery/mixed-DPI runs
remain future validation.

[Repeatable scripts and method](../tests/performance/README.md).
