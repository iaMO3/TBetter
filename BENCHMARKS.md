# TBetter benchmarks

## TBetter 0.7.20 · Three visible taskbars

We tested both builds on the same Windows 11 x64 PC with the bars visible even during fullscreen apps. The displays were 1920 × 1080, 1680 × 1050 and 900 × 1600. Frosted Glass, liquid glass menus and rounded hover were enabled. The menu used 65% opacity, 67% refraction and an 8 px radius. The test restored the original display settings.

| Workload | Build | Mean CPU | Mean GPU | Mean resident RAM | Mean dedicated GPU memory |
| --- | --- | ---: | ---: | ---: | ---: |
| Three bars, no menus | 0.7.19 | 1.81% | 7.64% | 40.12 MiB | 128.38 MiB |
| Three bars, no menus | 0.7.20 | 1.57% | 5.48% | 32.15 MiB | 105.97 MiB |
| Rotating menus | 0.7.19 | 1.75% | 7.02% | 40.09 MiB | 131.74 MiB |
| Rotating menus | 0.7.20 | 1.77% | 5.23% | 32.13 MiB | 106.28 MiB |

The no-menu runs lasted 30 seconds each. Windows CPU time is normalized across logical processors. GPU is the time-weighted busiest GPU engine for the app and recovery process. Resident memory includes the helper. Desktop composition and other applications are excluded. Screen activity varied. These are single-run observations on one PC. The brief menu test showed a small increase in CPU.

The renderer shares its graphics device and the blur behind neighboring taskbar sections. With the RAM limiter enabled, the shell uses a 32 MiB working-set ceiling for settled glass. Panels and Start keep their larger allowances. Frame counts on all three screens advanced during the 0.7.20 test.

Nine menu and submenu pairs took about 12 seconds per build. Three additional tall menus exercised commands near the bottom. All 12 command checks passed on 0.7.20. A regression test simulates a partially painted native menu.

After one warm-up per display, nine Start searches averaged **2.30 ms** on 0.7.20 and **2.35 ms** on 0.7.19. Medians were 2.19 ms and 2.25 ms. This measures the first key to expansion of the panel. File results and display scanout take additional time.

An isolated test of the unchanged icon cache reader loaded and validated 285 local icons across 31 runs. Median read and unpack time was 0.681 ms and the 95th percentile was 0.993 ms. This excludes drawing time.

## TBetter 0.7.19 · GPU glass on classic Windows menus

Windows 11 x64, three displays connected. The pre-change preview and the new build used Frosted Glass on the dock, liquid menus at 65% opacity and 67% refraction, an 8 px radius and no extra border. Rounded hover was off in the baseline and on in the release build. The pre-change build used compositor glass for menus. The new build shares the dock's GPU renderer with menus and allows the shell its existing 40 MiB panel working set while capture is active. Start retains its own allowance. The normal idle budget returns after capture stops.

| Scenario | Mean CPU | Mean GPU | Mean resident RAM | Mean dedicated GPU memory |
| --- | ---: | ---: | ---: | ---: |
| Before, normal auto-hide, no menus | 3.93% | 4.98% | 14.95 MiB | 95.02 MiB |
| Before, rotating menus | 15.95% | 4.82% | 11.31 MiB | 135.01 MiB |
| After, normal auto-hide, no menus | 0.64% | 2.16% | 40.12 MiB | 54.39 MiB |
| After, rotating menus | 1.01% | 2.80% | 39.99 MiB | 127.77 MiB |
| After, three bars visible, no menus | 1.87% | 8.06% | 39.68 MiB | 240.52 MiB |
| After, three bars visible, rotating menus | 2.15% | 7.91% | 40.09 MiB | 245.08 MiB |
| After, three bars hidden | 0.0065% | 0.00% | 8.55 MiB | 148.69 MiB |

Four additional menu and submenu pairs on each display under normal auto-hide produced the following process averages.

| Popup location | CPU | GPU | Resident RAM |
| --- | ---: | ---: | ---: |
| Left · 1680 × 1050 | 1.10% | 3.24% | 40.12 MiB |
| Main · 1920 × 1080 | 0.77% | 3.21% | 39.92 MiB |
| Portrait · 900 × 1600 | 0.61% | 2.27% | 39.52 MiB |

Each no-menu sample lasted 30 seconds. A test window opened a native Win32 menu and submenu over a patterned background and selected a known command. The normal rotation took about 12 seconds for nine pairs. Eight of nine commands passed before the change. All 27 passed after the change across the normal rotation, the per-display checks and six more pairs with all bars visible. The renderer presented 54 GPU menu surfaces. Testing covers classic Windows popups only.

CPU is normalized over logical processors. RAM is the combined resident working set of the shell and its recovery process. GPU is the time-weighted busiest GPU engine for those processes per sample, excluding Windows desktop composition and other applications. These short runs reflect changing screen activity, auto-hide and memory pressure. The baseline showed a high rate of page faults in a follow-up sample. The differences cannot isolate the shader's cost.

## TBetter 0.7.18 · Frosted Glass and compact call controls

One Windows 11 x64 desktop used three displays at 1920 × 1080, 1680 × 1050 and 900 × 1600. Frosted Glass and liquid glass menus were enabled. Nine warm Start searches completed after one warm-up per screen. The first key to the panel expanding averaged **2.90 ms** (2.03–4.24 ms). This measures the window region change. Result loading and display scanout take additional time.

| 45.4-second background sample | CPU | Mean working set | Peak working set |
| --- | ---: | ---: | ---: |
| After launch, while other tests and builds were in progress | 0.1247% | 12.95 MiB | 15.19 MiB |
| After the search test settled | 0.0280% | 13.26 MiB | 15.20 MiB |

CPU is combined process time for the shell and recovery process divided by elapsed time and logical processor count. Resident memory excludes GPU allocations. During repeated searches, the sampled working set peaked at 83.20 MiB. These were desktop sessions with background activity. Older quiet-idle runs used different conditions.

The workspace suite passed 868 tests with 14 ignored. A separate Windows compositor motion test passed on each screen. Windows exposed distinct microphone and headset buttons on all three. We checked the targets without toggling live audio.

In an isolated profile, the 0.7.13 updater handed over to the compatibility build. A second test handed over from that build to standard TBetter at the same version. Both passed the 20-second startup check and kept test pins and settings.

## TBetter 0.7.16 · Frosted Glass on three displays

On one Windows 11 PC, nine warm Start searches averaged **2.58 ms** from the first key to the search panel expanding (2.19–2.90 ms). After one warm-up per screen, the test repeated three times each at 1920 × 1080, 1680 × 1050 and 900 × 1600. All nine completed. This measures the window region changing. File indexing, results finishing and monitor scanout are outside the measurement.

The separate Windows compositor test passed on each display. The idle numbers below were collected on earlier builds.

## TBetter 0.7.14 · Three displays on Windows 11 x64

Live glass, the prayer widget and liquid menus were enabled. The taskbar refraction setting was 85%. The three displays ran at 1920 × 1080, 1680 × 1050 and 900 × 1600.

### Idle

The shell and recovery process used 109.375 ms of CPU time over 105.6 seconds on 16 logical processors. That averages **0.0065% of machine CPU**. The combined working set averaged **10.23 MiB** and peaked at **11.40 MiB** across 101 samples. Average private commit was 39.66 MiB. Playback was paused, all three bars were hidden and no menus were open.

These are observations from one PC. Opening panels can temporarily increase memory usage. The idle memory setting applies to the working set. Private commit and graphics memory are separate.

### Search and motion

After one warm-up per display, 24 searches completed without a timeout. The timer ran from the first keystroke until the expanded results pane accepted input. It excludes background file results and physical display latency.

| Display | Searches | Mean first key | Median first key |
|---|---:|---:|---:|
| Main, 1920 × 1080 | 8 | 2.83 ms | 2.91 ms |
| Left, 1680 × 1050 | 8 | 2.76 ms | 2.74 ms |
| Portrait, 900 × 1600 | 8 | 2.37 ms | 2.41 ms |
| Combined | 24 | 2.65 ms | 2.60 ms |

The DWM animation test passed on each display. A separate screen sampling pass detected movement in nine Start panel openings. Those samples do not measure every presented frame.


## 0.7.7 · Three displays on Windows 11 x64

### Idle working set

| Installed version | Elapsed | CPU | Mean MiB | Peak MiB | Page faults |
|---|---:|---:|---:|---:|---:|
| 0.7.6 | 158.95 s | 0.00922% | 15.03 | 15.223 | 26,908 |
| 0.7.7 | 154.02 s | 0.00380% | 15.15 | 15.223 | 12,761 |

The test used the 16 MB idle setting with live glass enabled. Both measurements include the shell and recovery process across all 16 logical processors. The 146 snapshots per run are about a second apart. Each peak was 15,962,112 bytes. Working set measures resident pages, including shared pages. It is different from committed memory. Fault counts include soft faults. Desktop activity and timer resolution affect these short observations. Playback was left alone.

The earlier 25.035 MiB observation had no record of the working-set allowance. In a separate reproduction, revealing the edge and sending a Shift key event without a panel raised the old shell limit from 15 to 40 MiB for 103 of 140 samples taken 50 ms apart. The same sequence on 0.7.7 kept the limit at 15 MiB. This reproduced the policy error. The earlier allocation remains unexplained. The recovery allowance is 0.25 MiB. Startup, panels, active search and the return to idle can exceed 16 MB. Start still gets up to 80 MiB for shell interaction and other active panels get 40 MiB.

### Search

Time in milliseconds from sending the first character to the expanded result pane accepting input. This measures a window region change. Display scanout and background file search can take longer. Each pass used an isolated trial of the release executable, a copy of the local profile and icon cache, three warm-ups and eight timed queries per monitor. The last comparison ran both versions back to back after installation.

| Build and run | Samples | Median | P95 | Slowest |
|---|---:|---:|---:|---:|
| 0.7.6 baseline | 24 | 2.525 | 3.222 | 3.26 |
| 0.7.7 before installation, first pass | 24 | 2.325 | 3.151 | 3.48 |
| 0.7.7 before installation, second pass | 24 | 2.620 | 3.353 | 5.64 |
| 0.7.6 matched retest | 24 | 2.270 | 2.978 | 3.93 |
| 0.7.7 matched retest | 24 | 2.235 | 2.954 | 3.08 |
| 0.7.6 all | 48 | 2.415 | 3.198 | 3.93 |
| 0.7.7 all | 72 | 2.390 | 3.148 | 5.64 |

The historical median was 2.37 ms. Across all 72 queries in 0.7.7 the median was 2.39 ms. The last matched comparison was 2.27 ms on the older build and 2.235 ms on the new one. These differences are small relative to run-to-run variation. The combined pre-installation median was 2.490 ms. No timed query failed. Changes include reusing prepared titles, avoiding locale reads on ordinary single-letter input and indexing duplicate Windows tools when the app catalog changes.

### Verification

- 836 standard Rust tests passed. Nine additional tests passed for real settings migration, DWM animation, keyboard receiver, audio, GPU, system metrics and game recognition. We skipped three tests that require a running T3 session in WSL or would change the desktop or foreground window.
- Live compositor checks covered 1920×1080, 1680×1050 and 900×1600. Windows recorded 2-pixel reveal strips on main and left and a 45-pixel right bar throughout both idle runs. No fullscreen game was launched.
- Checked cached icons at 200 ms, jumping by initial and scrolling on each screen. Rendered Start folders, app list, General settings and an Arabic calendar. These checks do not exercise every optional integration or ARM hardware.
- SHA-256 of the tested executable is `6891e6224761efa92c48f9e17ed5acd5495e83d57903278ea6cc8c60e3206725`.

## 0.7.6 · Start search

Two passes of eight queries on each of three Windows displays gave 48 timed searches per build. The comparison build was the locally installed 0.7.5 with idle improvements, before the new search changes. The two baseline runs had medians of 4.45 and 3.56 ms. The two 0.7.6 runs had medians of 2.40 and 2.35 ms.

| Measurement | Local 0.7.5 | 0.7.6 |
|---|---:|---:|
| First character, median | 4.03 ms | 2.37 ms |
| First character, 95th percentile | 6.29 ms | 3.05 ms |
| Main, 1920 × 1080, median | 4.11 ms | 2.28 ms |
| Left, 1680 × 1050, median | 3.65 ms | 2.31 ms |
| Right, 900 × 1600, median | 4.17 ms | 2.51 ms |
| Windows page faults during both search passes | 304,310 | 15,567 |
| Mean working set during search | 39.9 MiB | 74.7 MiB |
| Idle CPU, first run | 0.01466% | 0.00813% |
| Mean idle working set, first run | 14.685 MiB | 14.640 MiB |

Each pass used a separate trial profile with the same settings and populated icon cache. After one warm-up per screen, the harness timed the first character posted to the open Start panel until the results panel accepted clicks across its new width. The measurement includes layout, drawing commands and the Windows input region update. Physical display latency, opening Start and later file results are outside this interval. Windows page faults include soft faults. System load varied across runs.

The 80 MiB ceiling applies temporarily during Start interaction when memory limiting is on. It replaces a 40 MiB active ceiling. Start also reuses a drawing surface after the fade completes and prepares fixed search glyphs with the labels. The selected idle budget returns after inactivity.

Idle figures include the installed shell and recovery process, with the 16 MB setting, two auto-hidden bars and the right portrait bar visible. CPU is process time divided by elapsed time and 16 logical processors. Each window lasted 156–160 seconds. Three samples during the first 0.7.6 run exceeded 16 MiB, peaking at 25.04 MiB, versus a baseline peak of 15.22 MiB. A second 0.7.6 run averaged 0.00560% CPU and 11.66 MiB, peaking at 15.23 MiB. Median idle memory was about 15.16 MiB in all three windows. These are observations on one desktop.

---

## TBetter 0.7.4 · Idle memory options

The release adds a 12 MB choice to Settings → General → Limit idle memory. The following measurements come from the 12 MB prototype before the budget became selectable. Existing 10 MB and 16 MB settings retain their previous behavior. The limit covers the resident working sets of the shell and its recovery process at rest. Private committed memory can be higher.

## Three displays on Windows 11

The main 1920 × 1080 and left 1680 × 1050 displays used Auto. The 900 × 1600 portrait screen used Show. Live glass and animations stayed enabled. The 12 MB test kept all 262 app icons in the cache.

| Condition | Time | Mean CPU | Mean resident | Peak sampled resident | Page faults |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.7.3 at quiet idle, 16 MB | 212.1 s | 0.0097% | 14.57 MB | 15.95 MB | 49,686 |
| 12 MB at quiet idle, with the clock pressure check | 228.1 s | 0.0133% | 7.98 MB | 11.94 MB | 120,437 |
| 12 MB during media activity with the bars untouched | 159.9 s | 0.0886% | 9.83 MB | 12.00 MB | 701,995 |
| 12 MB during mixed playback and taskbar interaction | 191.7 s | 0.0464% | 10.46 MB | 28.96 MB | 337,875 |

These are observations on one computer. Process CPU time was divided by elapsed time and 16 logical processors. Resident memory was sampled roughly once per second in decimal MB. Mean private committed memory reached 39.23 MB during the 12 MB quiet run. Active panels and typing get extra room. The low idle average includes Windows reclaiming pages before clock redraws. Page faults include soft faults. A lower resident figure can come at the cost of more paging.

With audio levels active and no media change events, the prototype averaged 0.0624% CPU across 129.9 seconds. The restored 16 MB release averaged 0.0357% across 52.0 comparable seconds. The playback sessions differed in content and duration. For regular playback we recommend 16 MB.

## Responsiveness

The prototype reached the warm search layout in 2.43 ms median across 24 trials, eight per screen. The measurements track the input region change and exclude monitor scanout or later file and network results. Start input readiness took 1.50 ms median. All ten visible icons appeared in each screen’s first check 200 ms after opening All apps.

## Release checks

The Windows x64 release passed 228 tests, including configuration upgrades, budget accounting and compositor motion on the connected displays. The packaged app was also exercised in a separate profile with the 12 MB setting on.

In two runs of six All apps openings, one Start opening took 490 ms in the first run. The second run ranged from 1.49 to 6.72 ms. The checks covered all three monitors, scrolling, letter jumps and Back. One automated search run timed out waiting for the first character to change the input region on the portrait display. A complete repeat across all three screens passed 24 searches with a median warm search layout time of 3.55 ms, a maximum of 4.60 ms and a median Start input time of 1.50 ms. All ten visible icon rows were populated at the 200 ms check in all 12 list openings. The cause of the initial delays was not isolated. The release checks and prototype measurements ran at different times and under different background workloads.

---

# TBetter 0.7.3 on three displays

## Idle with the icon cache populated

On Windows 11, the main 1920 × 1080 and left 1680 × 1050 displays used Auto. The portrait 900 × 1600 display on the right used Show. Live glass, Calm motion at Snappy speed, native resizing and the 16 MB idle option stayed on. The installed app and recovery process both count toward CPU and memory.

| Build and interval | Duration | Mean CPU | Mean working set | Mean private bytes | Page faults |
| --- | ---: | ---: | ---: | ---: | ---: |
| Local icon-cache build · at rest | 146.2 s | 0.0160% | 14.78 MiB | 35.19 MiB | 99,284 |
| 0.7.3 · at rest | 153.4 s | 0.0096% | 14.79 MiB | 37.86 MiB | 32,377 |
| Local icon-cache build · full run | 153.6 s | 0.0280% | 15.10 MiB | 35.38 MiB | 187,717 |
| 0.7.3 · full run | 153.4 s | 0.0096% | 14.79 MiB | 37.86 MiB | 32,377 |

We sampled roughly once per second. At rest means the two hidden bars exposed only their 2 px edges and the visible bar exposed 45 px at both ends of the sample interval. Full runs include any changes to the bars or panels. The first build already had the icon cache. We restarted TBetter to install 0.7.3 and allowed it to settle before sampling. These short observations vary with uptime, background activity and Windows CPU time accounting. They do not isolate the cost of the cache or establish a fixed saving. No media playback was detected by the meter during these runs.

CPU is the sum of user and kernel process time divided by elapsed time and 16 logical processors. The idle budget covers resident pages, while private bytes include committed memory outside the working set. Active panels can exceed the idle budget. Page faults include soft faults.

## Start, search and icons

On the release executable, opening Start took **1.49 ms** median and the first key to the warm search layout took **2.45 ms** median across 24 trials, eight per screen. The previous local icon-cache build measured 1.50 ms and 2.52 ms respectively. These tests measure input region changes and exclude display scanout, indexing and the arrival of later file or web results.

We exercised All apps twice per screen, including an A–Z jump, scrolling and returning to Start. The installed cache held 262 icons in 1,063,684 bytes. A first launch without the cache took about seven seconds to populate it in the background on this PC.

| Instrumented list test | Before caching | Populated cache |
| --- | ---: | ---: |
| First opening with all ten visible icons painted | 275.07 ms | 4.45 ms |
| Icons ready at first paint | 1 of 10 | 10 of 10 |
| Scrolled views with all ten icons at first paint | 52 of 54 | 54 of 54 |
| 95th percentile time to paint a scrolled strip | 8.60 ms | 1.80 ms |

The list timings come from instrumented development builds before final tuning. The first opening was one observation per build. The scroll test used six openings and 54 scrolls across three screens. The updated list scrolls farther for the same input. The public binary contains no timing probes.

---

# TBetter 0.7.2 on three displays

A Windows 11 PC with 16 logical processors ran the installed shell and its recovery process. The 1920 × 1080 main display and 1680 × 1050 left display used Auto. The 900 × 1600 portrait display on the right used Show. Live glass, Calm motion at Snappy speed, native resizing and the 16 MB idle option were enabled throughout.

## Idle with one visible taskbar

| Build and interval | Duration | Mean CPU | Mean working set | Mean private bytes | Page faults |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before · local per-display build | 88.7 s | 0.1817% | 14.58 MiB | 45.52 MiB | 943,580 |
| 0.7.2 · first run | 99.8 s | 0.0098% | 13.91 MiB | 42.34 MiB | 59,118 |
| 0.7.2 · later run | 105.4 s | 0.0093% | 15.11 MiB | 42.64 MiB | 56,265 |

We sampled roughly once per second. The table includes intervals with one visible bar and two hidden bars at both endpoints, identified from the three input regions. The time-weighted average across both 0.7.2 intervals was **0.0095% CPU and 14.53 MiB resident**. The earlier all-hidden test used a different configuration.

Here are the complete sessions, including any temporary reveals.

| Build and interval | Duration | Mean CPU | Mean working set | Mean private bytes | Page faults |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before · local per-display build | 95.0 s | 0.1850% | 15.18 MiB | 45.52 MiB | 954,960 |
| 0.7.2 · first run | 99.8 s | 0.0098% | 13.91 MiB | 42.34 MiB | 59,118 |
| 0.7.2 · later run | 105.4 s | 0.0093% | 15.11 MiB | 42.64 MiB | 56,265 |

The baseline already had per-display controls. It was a local build based on 0.7.1. The first release sample followed a restart. The later sample followed the separate search test. Session age, media activity, tray updates and background traffic can all affect these numbers. Restarting a diagnostic build before the tray and memory fixes also lowered CPU to 0.0170% over 63 seconds and 0.0205% over the next 100-second sample. The difference between the long-running baseline and the new build cannot be attributed entirely to code changes. These short tests do not establish long-term usage or the cost of ongoing audio playback.

CPU is total process CPU time divided by elapsed time and 16 logical processors. Working set measures resident RAM, excluding GPU allocations. Page faults include pages still in memory. In Prefer low CPU mode, the shell checks for excessive paging during existing desktop checks and can reclaim memory while idle. Active panels and search retain their previous temporary headroom.

## Search and clock

An isolated copy of the release used the same display configuration. Across 12 warm searches, four per monitor, the median from first key to search layout was **4.50 ms** and the slowest was **5.04 ms**. This measures the panel changing width, not the end of the animation or completion of file indexing.

We repeated this test on the local pre-release build with the same two Auto settings and one Show setting. Durations include the test harness polling Windows for the layout change. These brief samples cannot resolve very small differences reliably.

| Three-display search | Median | Slowest |
| --- | ---: | ---: |
| Local build before optimization | 3.52 ms | 5.01 ms |
| 0.7.2 | 4.50 ms | 5.04 ms |

Clock-only captures from the portrait display showed the time one pixel below the date before the change. Both now occupy the same rows. The connected-display compositor test passed. Fullscreen gameplay was not verified in this release test.

---

# TBetter 0.7.1 on three displays

Windows 11 x64 with 16 logical processors, live glass, Calm motion at Snappy speed, automatic hiding and native window resizing. The three displays were 900 × 1600, 1680 × 1050 and 1920 × 1080. The 0.7.1 run used General → Limit idle memory → Prefer low CPU.

## Opening panels and searching

| Action | Trials per version | 0.7.0 median | 0.7.0 slowest | 0.7.1 median | 0.7.1 slowest |
| --- | ---: | ---: | ---: | ---: | ---: |
| Volume icon to mixer control available | 6 | 288.07 ms | 355.16 ms | 10.06 ms | 15.50 ms |
| Settings tab selected | 20 | 186.56 ms | 353.59 ms | 9.23 ms | 31.48 ms |
| First key to warm search layout | 12 | 3.95 ms | 5.49 ms | 3.02 ms | 5.02 ms |

An isolated copy of each release ran on the same PC. The volume test posted a mouse press and release on the dock and waited for Windows UI Automation to find the mixer button. The Settings test invoked five tabs in sequence and waited for the selected state. Search used the first change in panel width after the initial character. These times measure when the UI responds. The last frame of an animation, audio hardware initialization and completion of file searches can take longer. The reported five-second delay did not occur during the baseline test.

## Idle measurements

| Installed build | Sample | Mean CPU | Mean working set | Mean private bytes | Page faults |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.7.0 · 10 MB | 95.0 s | 0.408% | 8.32 MiB | 55.53 MiB | 1,926,859 |
| 0.7.1 · 16 MB, brief reveal | 95.1 s | 0.016% | 14.13 MiB | 41.42 MiB | 13,291 |
| 0.7.1 · 16 MB, hidden | 95.1 s | 0.008% | 15.00 MiB | 41.84 MiB | 5,726 |

Both processes are included. CPU is the change in process CPU time divided by elapsed time and 16 logical processors. Each run used 91 observations with roughly one second between readings. The first 0.7.1 sample caught a brief dock reveal on one display and includes temporary active memory. We started another observation window in the same session with the dock hidden on all three displays. The two intervals overlap and should not be averaged. Working set is resident memory. Private bytes measure committed memory, which can be greater. Page faults include pages already in RAM.

The older measurements below came from different sessions. Media events, system notifications and working set pressure can change idle results considerably. This comparison includes a different idle budget as well as code changes. It cannot isolate the cause of the earlier increase.

The optional 16 MB mode lets Windows reclaim the startup or interaction peak once when TBetter returns to rest with panels closed. It gives background callbacks room to run. Startup and interaction can temporarily use up to 40 MiB for the main process. Hidden AI usage alerts can take up to 15 seconds to refresh. Opening the meter requests a fresh reading immediately.

## Placement and rendering

Tested dragging Settings across three screens, including a portrait display with a negative desktop Y coordinate, and reopening it at its last position. The connected-display compositor test passed. The workspace previews were checked at desktop and phone widths, in fullscreen and with reduced motion.

---

# TBetter 0.7.0 on three displays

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

## TBetter 0.6.0 on three displays

A short check on 27 December 2026 with Windows 11 x64, 16 logical processors, three displays, live glass, Calm animations, native Windows resizing, the existing RAM limit and no tools open.

| Installed build | Sample | Mean CPU | Mean working set | Mean private bytes |
| --- | ---: | ---: | ---: | ---: |
| 0.5.1 | 45.35 s | 0.134% | 8.37 MiB | 44.34 MiB |
| 0.6.0 | 45.30 s | 0.019% | 8.29 MiB | 41.36 MiB |

Both samples include TBetter and its recovery process. CPU is the difference in total process CPU time divided by wall time and processor count. Memory is the mean of 45 samples taken about one second apart. The measurements exclude GPU allocations, Windows composition, Explorer, other processes and active integrations. The older build was already running. The new build had about one minute to settle. Dock visibility, desktop activity and background work were uncontrolled. These short runs show similar resident memory and do not establish a CPU improvement. The two samples use MiB. The older menu benchmark below uses decimal MB and stricter idle filtering.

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

With glass enabled, up to two click-through compositor surfaces can be reused during a sequence. TBetter hides each surface on close and drops the spare pool after 1.8 seconds without another return. Native menu handles and worker lifetimes are separate. The menu feature has no repeating cleanup timer while idle.

## Method and limits

- Each condition used a fresh start. The pin fix was present in all three. The off and original runs used the same executable with the menu option changed. The optimized run used the updated build. There was one matched run per condition, in original, off, optimized order. Early exploratory runs were excluded from this comparison.
- A separate test window opened native Windows popup menus, sent keyboard events to its own menu and checked the selected command. After two warm-up pairs, it opened 18 root menus and 18 submenus, rotating across the three displays. Each pair took about one second. Both glass runs styled all 36 menus. The off run styled none.
- Visibility means Windows reported a visible native popup. Glass applied means the menu had the requested alpha and the TBetter backdrop window immediately behind it. These timings include detection intervals and Windows animation time. They do not measure pixel presentation or guarantee the same speed on other hardware.
- CPU is total process time divided by wall time and 16 logical processors. RAM uses decimal MB. Working sets and private bytes were sampled around every 30 ms during openings. Metrics include TBetter and its recovery process. They exclude the test application, Explorer, Desktop Window Manager, and GPU allocations.
- Idle sampling used 45 roughly one-second intervals per run and five visibility checks per interval. Intervals with a visible dock and the next three intervals were excluded. Desktop activity and Windows CPU accounting granularity affect short measurements. The search working set can rise temporarily to 40 MiB under the limiter.
- The measured release profile used size optimization, thin LTO and eight codegen units. The public binary was rebuilt from the same Rust sources with local source paths remapped.
