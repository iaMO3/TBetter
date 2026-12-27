# Smooth Enhanced 0.7.0 on three displays

Windows 11 x64, 16 logical processors, live glass, Calm motion, native resizing and the existing RAM limit. Display sizes were 900 × 1600, 1680 × 1050 and 1920 × 1080. Optional background integrations were off.

| Installed build | Sample | Mean CPU | Mean working set | Mean private bytes |
| --- | ---: | ---: | ---: | ---: |
| 0.6.0 | 45.30 s | 0.019% | 8.29 MiB | 41.36 MiB |
| 0.7.0 | 2 × 45 readings | 0.072% | 8.39 MiB | 53.77 MiB |

Both rows include the recovery process. Two quiet runs of 45 readings each measured 0.078% and 0.067% CPU. A separate sample during site playback testing averaged 0.876% CPU and 8.39 MiB resident. It is excluded from the idle average. CPU is the total process CPU change divided by wall time and processor count. The working set counts memory currently resident. Private commit, GPU resources, Explorer and Windows composition have different costs. These short samples from separate runs do not establish a meaningful idle CPU difference.

## Search and launch checks

For each build an isolated preview received the first character of four queries on each display, followed by the rest at 35 ms intervals. The test polled for the Start panel to change width at roughly 1 ms intervals. It waited for Start to return after Escape. These are warm input-to-layout times, excluding display scanout, application launch and cold indexing.

| Build | Median first character | Slowest of 12 | Search CPU | Mean resident during search |
| --- | ---: | ---: | ---: | ---: |
| 0.6.0 | 3.01 ms | 4.53 ms | 0.463% | 41.79 MB |
| 0.7.0 | 3.01 ms | 4.54 ms | 0.456% | 41.72 MB |

The preview used a copy of the settings. The separate screen-edge response median was about 1.49 ms for 0.7.0. An initial unprimed edge response took 21 ms. A manual trigger of the installed sign-in task produced a process after 174 ms. This does not time a real sign-in or guarantee a first visible frame before Explorer.

209 automated checks and one Windows compositor test passed. No personal email, paired Android device, live Discord call or unattended update was used to validate external services. The film and site use animated demonstrations with sample data.

## Smooth Enhanced 0.6.0 on three displays

A short check on 27 December 2026 with Windows 11 x64, 16 logical processors, three displays, live glass, Calm animations, native Windows resizing, the existing RAM limit and no tools open.

| Installed build | Sample | Mean CPU | Mean working set | Mean private bytes |
| --- | ---: | ---: | ---: | ---: |
| 0.5.1 | 45.35 s | 0.134% | 8.37 MiB | 44.34 MiB |
| 0.6.0 | 45.30 s | 0.019% | 8.29 MiB | 41.36 MiB |

Both samples include Smooth and its recovery process. CPU is the difference in total process CPU time divided by wall time and processor count. Memory is the mean of 45 samples taken about one second apart. The measurements exclude GPU allocations, Windows composition, Explorer, other processes and active integrations. The older build was already running. The new build had about one minute to settle. Dock visibility, desktop activity and background work were uncontrolled. These short runs show similar resident memory and do not establish a CPU improvement. The two samples use MiB. The older menu benchmark below uses decimal MB and stricter idle filtering.

The workspace suite passed 207 tests, with five environment-specific tests skipped. The Windows compositor test also passed separately across connected displays. Render checks used synthetic data. Live mail accounts, phone actions and call disconnection were not tested.

# Glass menu measurements in 0.5.1

Measured on 26 December 2026 on a Windows 11 x64 PC with 16 logical processors and three displays (1920×1080, 1680×1050 and 900×1600). All three docks used live glass. The optional RAM limiter was enabled. The active menu settings were 82% opacity and 10 px radius.

## Installed processes at rest

| Metric | Glass menus off | Original glass menus | Optimized glass menus |
| --- | ---: | ---: | ---: |
| Settled sample time | 46.04 s | 38.87 s | 32.70 s |
| Mean CPU | 0.0233% | 0.0276% | 0.0209% |
| Resident RAM | 8.740 MB | 8.750 MB | 8.763 MB |
| Mean private commit | 42.86 MB | 41.22 MB | 34.56 MB |

Idle CPU and resident memory were effectively flat. The observed RAM difference between optimized and off was about 23 kB. Private commit changed across runs as other shell features loaded. These samples do not establish an idle CPU or private-memory saving.

## Opening menus

| Metric | Off | Original | Optimized |
| --- | ---: | ---: | ---: |
| Mean CPU | 0.0154% | 0.4162% | 0.3803% |
| CPU time over about 19 s | 46.88 ms | 1,265.63 ms | 1,156.25 ms |
| Mean resident RAM | 8.741 MB | 8.746 MB | 8.733 MB |
| Peak sampled resident RAM | 8.782 MB | 8.794 MB | 8.782 MB |
| Mean private commit | 42.80 MB | 35.81 MB | 36.11 MB |
| Median native visibility | 4.84 ms | 5.10 ms | 4.25 ms |
| Median glass applied | — | 23.52 ms | 14.32 ms |
| 95th percentile glass applied | — | 26.85 ms | 23.05 ms |
| Completed keyboard selections | 18/18 | 18/18 | 18/18 |

With glass enabled, up to two click-through compositor surfaces can be reused during a sequence. Smooth hides each surface on close and drops the spare pool after 1.8 seconds without another return. Native menu handles and worker lifetimes are separate. The menu feature has no repeating cleanup timer while idle.

## Method and limits

- Each condition used a fresh start. The pin fix was present in all three. The off and original runs used the same executable with the menu option changed. The optimized run used the updated build. There was one matched run per condition, in original, off, optimized order. Early exploratory runs were excluded from this comparison.
- A separate test window opened native Windows popup menus, sent keyboard events to its own menu and checked the selected command. After two warm-up pairs, it opened 18 root menus and 18 submenus, rotating across the three displays. Each pair took about one second. Both glass runs styled all 36 menus. The off run styled none.
- Visibility means Windows reported a visible native popup. Glass applied means the menu had the requested alpha and the Smooth backdrop window immediately behind it. These timings include detection intervals and Windows animation time. They do not measure pixel presentation or guarantee the same speed on other hardware.
- CPU is total process time divided by wall time and 16 logical processors. RAM uses decimal MB. Working sets and private bytes were sampled around every 30 ms during openings. Metrics include Smooth and its recovery process. They exclude the test application, Explorer, Desktop Window Manager, and GPU allocations.
- Idle sampling used 45 roughly one-second intervals per run and five visibility checks per interval. Intervals with a visible dock and the next three intervals were excluded. Desktop activity and Windows CPU accounting granularity affect short measurements. The search working set can rise temporarily to 40 MiB under the limiter.
- The measured release profile used size optimization, thin LTO and eight codegen units. The public binary was rebuilt from the same Rust sources with local source paths remapped.
