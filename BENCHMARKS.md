# Glass menu measurements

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
