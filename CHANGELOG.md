# TBetter releases

## TBetter 0.7.18

- Frosted Glass uses a stronger color treatment, a diffuse center and sharper refracted edges across the dock, panels and liquid glass menus. Existing appearance settings carry over.
- The Discord tile keeps the app, mic and headset icons on horizontal and vertical bars. Hover to see labels. The tile also recognizes PTB and Canary.
- A [one-time update for Smooth Enhanced](https://github.com/iaMO3/Smooth-Enhanced/releases/tag/v0.7.18) preserves the Windows x64 installation and moves subsequent update checks to TBetter.
- [Three-display performance and migration tests](BENCHMARKS.md) cover both release builds.

## TBetter 0.7.17

Choose **Settings → Appearance → Background → Frosted Glass**. This is a name change only. Existing settings and imported presets keep the same blur, tint and refraction.

## TBetter 0.7.16

- Choose **Settings → Appearance → Background → Frosted Glass** for a frosted live view with light bending around the edges. Use **Tint** to change contrast and **Taskbar · Color refraction** for the dock edge. Frosted Glass uses the Windows compositor. Power saving can temporarily switch to wallpaper.
- Dock highlights now sit inside the glass, with rounded corners that follow the island. The pointer target stays the same size.
- TBetter now uses the same name across the Rust workspace, Windows resources, documentation and website. Existing installations keep their settings, sign-in tasks and pins.

## TBetter 0.7.15

- In **Settings → Appearance → Start · Border**, move the slider to soften the colored edge around Start and its folders. At **0%** the edge disappears and live glass stays on. The default is **100%**. Taskbar glow and classic menu borders keep their own settings.
- **Tools → Features** now shows the name beside each of its 17 switches. You can also reach it from **Settings → Appearance → Desktop features → Manage**.
- Look for the folded T on the Windows executable and the new TBetter lettering on the website.

## TBetter 0.7.14

### TBetter for Windows 11

This release adds a live glass finish to the taskbar and updates classic Windows menus with a thinner edge and a darker center.

- In **Settings → Appearance**, use **Taskbar · Color refraction** to change the effect. Set it to zero for the previous taskbar finish. **Dock edge glow** controls the outline separately.
- Choose **Live**, enable **Glass menus** and **Liquid glass menus**, then set the opacity, corner radius, refraction and border. Windows still handles commands, keyboard selection and submenus.
- The two-pixel gap below maximized Chromium windows is now covered in **When in the way** mode as well as **Always**.

### Upgrading from versions before 0.7.14

Download [TBetter.exe](https://github.com/iaMO3/TBetter/releases/download/v0.7.14/TBetter.exe) once and verify it against [SHA256SUMS.txt](https://github.com/iaMO3/TBetter/releases/download/v0.7.14/SHA256SUMS.txt). Run `.\TBetter.exe --install` from the download folder in PowerShell. Existing settings, pins and sign-in paths carry over. Older versions checked the previous repository address, so this first upgrade is manual. Future releases are available in **Settings → General → Check for updates**.

This experimental x64 build is unsigned.

## TBetter 0.7.13

### Prayer times hotfix

Fixes an issue that could show prayer times one hour late in Casablanca when Windows and the prayer calendar used different time-zone rules.

- When the selected city shares your Windows time zone, TBetter uses the same clock rules as the taskbar. Cities in other time zones keep their own local schedules.
- TBetter refreshes the timetable when Windows reports a clock or time-zone change.
- Your city, calculation method, language and manual adjustments stay as you set them.

If you subtracted 60 minutes to work around this issue, undo only that adjustment in **Settings → Prayer times**. Otherwise, no settings changes are needed.

## TBetter 0.7.12

### Liquid glass for classic Windows menus

Open **Settings → Appearance**, choose **Live**, then enable **Glass menus** and **Liquid glass menus**. Existing menu settings stay as they are until you opt in.

- Adjust **Color refraction** and **Menu border** separately. Set either to zero to remove it.
- Turn **Rounded hover** on to add a soft highlight behind the selected row. It follows mouse and keyboard selection. Windows keeps its own highlight, text, icons, shortcuts and commands.
- Adjust opacity from 60% to 100% and corner radius from 0 to 18 px. Lower the opacity to see more of the glass and highlight.
- The new controls are available in all 40 interface languages. Tracking runs only while a supported popup is open.

This works with classic Windows menus and submenus. Apps that draw their own menus, the modern Windows 11 panel, high contrast and protected windows can keep their original appearance. To try a classic Explorer menu, choose **Show more options**.

## TBetter 0.7.11

### Less work in the background

- Tray updates now decode only the text an app supplies and skip redundant tooltip and image copies. Animated icons and changing battery readings still update as they arrive.
- During bursts of cursor events, TBetter checks foreground window bounds at the existing 16 ms movement interval. The check stops when the pointer rests, and native window dragging keeps its usual events.
- Modern app icons use their existing transparency. Older icons still use the Windows transparency mask.
- Notification and badge checks request file attributes only until Windows reports a change or a refresh is due. Window checks reuse the list Windows already returned when there are no extra Store windows.
- Keep your current prayer timetable, app icon cache, live glass, animation speed and per-display settings. This patch leaves the idle memory limit unchanged.

## TBetter 0.7.10

### Prayer times on your taskbar

Open **Settings → Prayer times**. Choose your city and calculation method, then enable **Show on the taskbar**. Click the next prayer for the full schedule. TBetter calculates times locally in Rust in the selected city's time zone. No separate prayer app is required.

- Choose from 12 presets or enter custom angles. Adjust Asr, high-latitude rules, individual times and reminders. Compare the results with your local mosque, especially when times are estimated.
- City searches go to [Open-Meteo](https://open-meteo.com/en/docs/geocoding-api). To set a location offline, enter latitude, longitude and an IANA time zone in the City field, for example **3.14, 101.69, Asia/Kuala_Lumpur**.
- Choose **Widget language → العربية** for Arabic prayer names and a right-to-left schedule. Eastern Arabic digits are optional. Choose Automatic to follow TBetter.

### Language and calls

- **Settings → General → Language** offers 40 interface languages. More display, glass, update, prayer and call controls now follow that choice. Some advanced descriptions still use English. English settings names remain searchable.
- Use **Call controls** to mute, deafen or disconnect through Discord's desktop controls. These actions require Discord to expose the corresponding English accessibility labels. Windows audio controls are separate and affect other apps.

## TBetter 0.7.9

### Volume and brightness

- Read the live percentage beside the slider, even at 100%. The mixer arrow stays in place. Muted output shows 0%.
- New profiles show percentages by default. If an existing PC hides them, turn on Settings → Quick settings → Show percentages.

### Taskbar and updates

- Select a monitor in Settings → Bar or Islands to set auto-hide and fullscreen hiding independently. TBetter reacts faster when a fullscreen player moves in front without taking focus.
- Click the tray arrow for background app icons. Right-click it to choose which icons stay on the bar.
- Check for updates from General or About, even when background update checks are off.
- With the 12 MB idle budget, you can allow 16 MB during playback under General.

### Installation

Windows 11 x64. This experimental build is unsigned. For a manual install, compare the SHA-256 of TBetter.exe with SHA256SUMS.txt. Existing settings are preserved.

## TBetter 0.7.7

- Merged [upstream 0.7.1](https://github.com/fursonek/smooth/blob/0b93af734ee2cc3ff02f89d10e24eb874bd22107/CHANGELOG.md), including its notification timing and Electron click fixes. New options include vertical bars, Start folders, virtual desktops, app badges, drag and drop, text recognition, QR codes, encrypted clipboard history and a searchable Settings panel.
- Preserved TBetter’s per-display visibility rules, live glass, icon cache and classic menu controls. Arabic and Persian use right-to-left layouts.
- Revealing an auto-hidden edge or pressing a modifier alone keeps the idle working-set limit in place. Opening a panel still allows extra room for interaction. General settings now show the shell's latest idle memory sample.
- Reuse text layouts during Start interaction, skip calculator locale lookups for ordinary letters and check for duplicate Windows tools when the installed app list changes.
- [See the full feature guide](README.md#feature-guide) and [three-monitor measurements](BENCHMARKS.md). On one PC the installed shell and guard averaged 0.00380% idle CPU and 15.15 MiB of resident memory. Median warm response was 2.39 ms over 72 searches.

## TBetter 0.7.6

- Reuse a drawing surface after the Start transition finishes. Release it before caching the closed panel.
- Prepare the search and action glyphs with the fixed labels while Start is open.
- With memory limiting enabled, temporarily allow 80 MiB of resident memory during Start interaction to reduce page faults. Keep the existing idle budgets and restore them after inactivity.
- Check for memory pressure before large idle redraws. Reuse unchanged usage summaries and batch background updates while the AI limits panel is closed.

## TBetter 0.7.5

- Match the hover highlight to the glass corner radius on Now Playing and other single-button islands. Update the corners even when the panel size stays the same.
- Prioritize the first typed character in Start and avoid refreshing other taskbars for search-only edits.
- Reuse cached app icons during loading and retry failed Windows input-region updates.

## TBetter 0.7.4

- Choose a 10, 12 or 16 MB idle memory budget in Settings → General. Updates keep existing budgets and leave the limiter off if it was off.
- In 12 MB mode, check memory pressure before the clock redraws so text and background updates have room to run together.
- Keep extra working space available for Start, search and panel animations.
- Update the English and Polish settings labels. The former Prefer low CPU option corresponds to 16 MB.

The 12 MB setting can increase paging during media playback. [Test results](BENCHMARKS.md)

## TBetter 0.7.3

- Cache small app pictures locally and load them in batches so the All apps list opens with fewer placeholders. Search and alphabet jumps can bypass background loading.
- Scroll three rows per wheel notch in All apps and keep the transition back to Start fluid.
- Speed up short searches and reuse text layouts while Start is open.
- Batch audio meter samples for compositor animation and reuse session data when checking usage limits.
- Keep the existing 16 MB idle option and per-display controls.

See [Benchmarks](BENCHMARKS.md) for measurements and test conditions.

## TBetter 0.7.2

- Choose a position and visibility mode per display under Settings → Bar. TBetter remembers individual screens and falls back to the primary if the only enabled screen disconnects.
- Keep the clock on a second screen while a fullscreen app takes over its own display.
- Align the weekday, date and semibold clock on the same text baseline.
- Skip dock redraws for changes to unpinned tray icons that leave the displayed controls unchanged.
- In Prefer low CPU mode, detect bursts of page faults while the dock is idle and release working set pressure under the same memory limit.

See [Benchmarks](BENCHMARKS.md) for test conditions and results.

## TBetter 0.7.1

- Drag Settings by its header and reopen it on the same display. The panel fits itself to smaller screens.
- Show Quick settings using cached audio and power data while Windows refreshes devices in the background.
- Give panels and search temporary memory headroom during interaction. General now offers a 16 MB idle budget alongside the existing 10 MB option.
- Combine redundant media notifications. Defer some AI usage checks while the bar is hidden.
- Rebuild workspace, restore and tiling previews with independently sized windows and animated content. [Try them here](https://iamo3.github.io/TBetter/#sets).

See [Benchmarks](BENCHMARKS.md) for measurements and limitations.

## TBetter 0.7.0

[Watch the launch film](https://iamo3.github.io/TBetter/assets/launch.mp4) · [Explore the interactive tour](https://iamo3.github.io/TBetter/) · [Read the test notes](https://github.com/iaMO3/TBetter/blob/main/BENCHMARKS.md)

- Open **Desktop tools → Features** to choose tools, show download progress on the dock, enable online lyrics or opt into idle updates.
- Adjust **Dock edge glow** from 100% to 0% in Appearance. A zero setting removes the outline while keeping the live backdrop.
- Set a background picture behind the glass, choose individual panel finishes and adjust menu corners and opacity.
- Browse a month and a selected day together. Add plans with natural dates, find gaps and hear an alert when a reminder is due.
- Preview plain-text mail over IMAPS. Use quick replies with compatible Android notifications through KDE Connect and qdbus.
- The optional [Early Start script](https://github.com/iaMO3/TBetter/blob/main/Enable-EarlyStart.ps1) replaces the installed app’s normal Windows startup entry with a per-user sign-in trigger. There is no added delay. Windows controls the order in which applications appear.

## TBetter 0.6.0

Right-click the dock and open **Desktop tools**, or type a tool name in Start. Press **F1** in a panel for keyboard shortcuts.

- Save nine named workspaces with monitor-relative positions, optional HTTPS links and quiet mode. Opt in to remembering the previous session.
- Choose from six Alt+Tab layouts, 61 glass finishes and eight accent presets. Keep native resizing or switch on tiling with Ctrl+Alt+G.
- Search plain-text notebooks, reuse calculator history, check calendar gaps and see estimated download activity.
- Adjust individual app volumes from the dock, switch audio devices and open call controls. Follow your own timed LRC files from the album cover.
- Connect one IMAPS inbox for recent message headers, or use a paired Android phone through KDE Connect. Availability varies by provider, device, app and installed tools.

**Windows 11 x64 · experimental · unsigned.** Verify the SHA-256 file before use. Run `TBetter.exe --try` to preview alongside Windows. Back up existing settings and quit other copies before installing.

[Tour and interactive previews](https://iamo3.github.io/TBetter/) · [Setup, privacy and limitations](https://github.com/iaMO3/TBetter/tree/v0.6.0#desktop-tools)

207 automated tests passed plus a separate compositor test across the connected displays. Mail was checked with simulated data. Live provider authentication, Android actions and Discord hang-up were not exercised.

## TBetter 0.5.1

- Add live glass to supported classic Windows menus and submenus. Adjust opacity and radius in Appearance.
- Reuse up to two glass surfaces for rapid reopenings. In the three-screen benchmark the median time to apply glass fell from 23.52 ms to 14.32 ms.
- Group a running app with its pinned executable when Windows reports a separate app ID.
- Keep Start responsive with precomputed search data and temporary memory headroom.
- Point the release checker to the TBetter repository.

Download **TBetter.exe** for Windows 11 x64. This is an unsigned build. Compare its SHA-256 against **SHA256SUMS.txt**. Try it with `./TBetter.exe --try` before using it as your taskbar. Native glass menus require normal mode. TBetter shares the original TBetter configuration and installation location.

[Website](https://iamo3.github.io/TBetter/) · [Silent film](https://iamo3.github.io/TBetter/assets/TBetter.mp4) · [Measurements](https://github.com/iaMO3/TBetter/blob/main/BENCHMARKS.md)

Derived from [the upstream project](https://github.com/fursonek/smooth) under GPL-3.0-only.

### Source history

Modified 26 December 2026 by iaMO3 and based on the upstream 0.5.0 development tree at 54532c4. The TBetter branch also adjusts the dock layout, media controls, device readings, live overlays, window sizing and optional account meters. [Earlier changes](https://github.com/fursonek/smooth/blob/54532c464760170e32c128003fa35e560bff170e/CHANGELOG.md).
