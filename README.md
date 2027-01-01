<p align="center"><a href="https://iamo3.github.io/TBetter/"><img src="docs/assets/overview.jpg?v=16" width="100%" alt="TBetter. A floating glass dock with media, apps and quick settings on Windows 11."></a></p>

<p align="center">
  <a href="https://github.com/iaMO3/TBetter/releases/download/v0.7.20/TBetter.exe"><b>Download for Windows x64</b></a>　·　
  <a href="https://iamo3.github.io/TBetter/">Explore the website</a>　·　
  <a href="https://iamo3.github.io/TBetter/assets/launch.mp4">Watch the launch film</a>　·　
  <a href="https://iamo3.github.io/TBetter/#studio">Try the design gallery</a>
</p>

# <img src="docs/assets/mark.svg" width="36" alt=""> TBetter

A Windows 11 shell written in Rust. Keep Start, media, quick settings and your running apps on a floating dock, with live glass that follows what’s behind it. Use it across landscape and portrait screens while Windows handles resizing and snapping.

**v0.7.20** is an experimental, unsigned x64 release. This independent fork builds on [the work of fursonek and contributors](https://github.com/fursonek/smooth). Upgrades reuse the existing settings and installation directories. For a fresh install the data folder is `%LOCALAPPDATA%\TBetter`. Quit any other copy before switching.

## New in 0.7.20

- **Frosted Glass** shares one graphics device across monitors. Neighboring taskbar sections reuse the same blur while keeping their own refraction, tint and radius. Choose **Settings → Appearance → Background → Frosted Glass**. [How screen capture works](https://iamo3.github.io/TBetter/privacy.html)
- **Classic menus** wait for every visible command to finish painting before applying the foreground effect. This fixes faded text and icons near the bottom of long menus. Enable **Glass menus** and **Liquid glass menus** in Appearance.
- **Upgrading from Smooth Enhanced?** Check for updates in the app. The [one-time upgrade](#upgrading-from-smooth-enhanced) keeps your settings and pins.

![Classic Windows menu with Frosted Glass and a soft selection](docs/assets/menu-019.png) ![View submenu with Small icons selected](docs/assets/submenu-019.png)

Turn on **Rounded hover** for a soft highlight. On compatible menus TBetter separates the text and icons from the menu background, keeping them clear at lower opacity.

Select **Live** for Windows blur without display capture. Frosted Glass uses more power and memory while visible. When Windows cannot exclude a menu from capture, the menu uses its compositor backdrop.

With all three bars visible, TBetter averaged **1.57% CPU**, **5.48% GPU** and **32.15 MiB** of resident RAM in a 30-second test. Nine warm searches averaged **2.30 ms** from the first key to panel expansion. [Compare with 0.7.19 and see menu costs](BENCHMARKS.md)

## Introduced in 0.7.16

- Choose **Settings → Appearance → Background → Frosted Glass** for a frosted live view with light bending around the edges. Use **Tint** to change contrast and **Taskbar · Color refraction** for the dock edge. Frosted Glass uses the Windows compositor. Power saving can temporarily switch to wallpaper.
- Dock highlights now sit inside the glass, with rounded corners that follow the island. The pointer target stays the same size.
- TBetter now uses the same name across the Rust workspace, Windows resources, documentation and website. Existing installations keep their settings, sign-in tasks and pins.

Nine warm searches with Frosted Glass enabled averaged **2.58 ms** from the first key to the panel expanding on a three-display setup. [Test conditions](BENCHMARKS.md)

## Introduced in 0.7.15

- In **Settings → Appearance → Start · Border**, move the slider to soften the colored edge around Start and its folders. At **0%** the edge disappears and live glass stays on. The default is **100%**. Taskbar glow and classic menu borders keep their own settings.
- **Tools → Features** now shows the name beside each of its 17 switches. You can also reach it from **Settings → Appearance → Desktop features → Manage**.
- Look for the folded T on the Windows executable and the new TBetter lettering on the website.

### Upgrading from Smooth Enhanced

On Windows 11 x64, open **General → Check for updates** or **About → Look for a new one**. Select the update to TBetter. If automatic installation is enabled, supported versions can update when the PC is idle. After the upgrade, TBetter checks its own release feed.

If the updater is missing or disabled, download [TBetter.exe](https://github.com/iaMO3/TBetter/releases/download/v0.7.20/TBetter.exe), verify [SHA256SUMS.txt](https://github.com/iaMO3/TBetter/releases/download/v0.7.20/SHA256SUMS.txt), then run `.\TBetter.exe --install` from the download folder in PowerShell. Keep the existing installation and use the same Windows account to retain settings, pins and sign-in paths.

The previous GitHub address now hosts the compatibility update. If you cloned the source before the rename, run `git remote set-url origin https://github.com/iaMO3/TBetter.git` in your clone.

This experimental x64 build is unsigned.

## Introduced in 0.7.14

### TBetter for Windows 11

This release adds a live glass finish to the taskbar and updates classic Windows menus with a thinner edge and a darker center.

- In **Settings → Appearance**, use **Taskbar · Color refraction** to change the effect. Set it to zero for the previous taskbar finish. **Dock edge glow** controls the outline separately.
- Choose **Live**, enable **Glass menus** and **Liquid glass menus**, then set the opacity, corner radius, refraction and border. Windows still handles commands, keyboard selection and submenus.
- The two-pixel gap below maximized Chromium windows is now covered in **When in the way** mode as well as **Always**.

### Tested on three displays

With prayer times and liquid glass enabled, TBetter and its recovery process averaged **0.0065% CPU** and **10.23 MiB of resident RAM** during 105.6 seconds of quiet idle with all three bars hidden. In 24 warm searches, the results panel accepted the first key in **2.65 ms on average**. [See the test conditions and per-display results](BENCHMARKS.md).

## Introduced in 0.7.13

### Prayer times hotfix

Fixes an issue that could show prayer times one hour late in Casablanca when Windows and the prayer calendar used different time-zone rules.

- When the selected city shares your Windows time zone, TBetter uses the same clock rules as the taskbar. Cities in other time zones keep their own local schedules.
- TBetter refreshes the timetable when Windows reports a clock or time-zone change.
- Your city, calculation method, language and manual adjustments stay as you set them.

If you subtracted 60 minutes to work around this issue, undo only that adjustment in **Settings → Prayer times**. Otherwise, no settings changes are needed.

## Introduced in 0.7.12

### Liquid glass for classic Windows menus

Open **Settings → Appearance**, choose **Live** or **Frosted Glass**, then enable **Glass menus** and **Liquid glass menus**. Existing menu settings stay as they are until you opt in.

- Adjust **Color refraction** and **Menu border** separately. Set either to zero to remove it.
- Turn **Rounded hover** on to add a soft highlight behind the selected row. It follows mouse and keyboard selection. Windows keeps its own highlight, text, icons, shortcuts and commands.
- Adjust opacity from 60% to 100% and corner radius from 0 to 18 px. Lower the opacity to see more of the glass and highlight.
- The new controls are available in all 40 interface languages. Tracking runs only while a supported popup is open.

This works with classic Windows menus and submenus. Apps that draw their own menus, the modern Windows 11 panel, high contrast and protected windows can keep their original appearance. To try a classic Explorer menu, choose **Show more options**.

On one three-display Windows 11 PC, the light and dark menu tests opened 12 classic popups and all six submenu commands returned the expected result. With liquid glass enabled and menus closed, the two TBetter processes averaged 0.0081% total-system CPU and 10.91 MiB of combined working set over 60 seconds. This is a single idle sample. Opening menus and other activity can use more memory.

## Introduced in 0.7.11

### Less work in the background

- Tray updates now decode only the text an app supplies and skip redundant tooltip and image copies. Animated icons and changing battery readings still update as they arrive.
- During bursts of cursor events, TBetter checks foreground window bounds at the existing 16 ms movement interval. The check stops when the pointer rests, and native window dragging keeps its usual events.
- Modern app icons use their existing transparency. Older icons still use the Windows transparency mask.
- Notification and badge checks request file attributes only until Windows reports a change or a refresh is due. Window checks reuse the list Windows already returned when there are no extra Store windows.
- Keep your current prayer timetable, app icon cache, live glass, animation speed and per-display settings. This patch leaves the idle memory limit unchanged.

## Introduced in 0.7.10

### Prayer times on your taskbar

Open **Settings → Prayer times**. Choose your city and calculation method, then enable **Show on the taskbar**. Click the next prayer for the full schedule. TBetter calculates times locally in Rust in the selected city's time zone. No separate prayer app is required.

- Choose from 12 presets or enter custom angles. Adjust Asr, high-latitude rules, individual times and reminders. Compare the results with your local mosque, especially when times are estimated.
- City searches go to [Open-Meteo](https://open-meteo.com/en/docs/geocoding-api). To set a location offline, enter latitude, longitude and an IANA time zone in the City field, for example **3.14, 101.69, Asia/Kuala_Lumpur**.
- Choose **Widget language → العربية** for Arabic prayer names and a right-to-left schedule. Eastern Arabic digits are optional. Choose Automatic to follow TBetter.

### Language and calls

- **Settings → General → Language** offers 40 interface languages. More display, glass, update, prayer and call controls now follow that choice. Some advanced descriptions still use English. English settings names remain searchable.
- Click the Discord icon to open **Call controls** and disconnect from a call. The microphone and headset shortcuts use Discord’s English accessibility labels. Windows audio controls are separate and affect other apps.

### Also available since 0.7.9

**Volume and brightness** now have a dedicated percentage beside each slider. If your PC already has a saved profile, turn on **Settings → Quick settings → Show percentages**. New profiles show them automatically.

- Click a screen in **Bar** or **Islands** to set auto-hide and fullscreen hiding separately. Fullscreen players that come forward without focus now get a faster response.
- Click the tray arrow for background app icons. Right-click to manage which ones stay visible.
- Under **General**, the 12 MB idle budget can allow 16 MB during playback.
- Use **General → Check for updates** or **About** to update manually. On 0.7.7, open **About → Look for a new one** or **Look again**, then **See what is new → Update now**.

| [Start folders](https://iamo3.github.io/TBetter/#new) | [Per-screen bars](https://iamo3.github.io/TBetter/#new) | [Clipboard history](https://iamo3.github.io/TBetter/#new) |
|:---:|:---:|:---:|
| ![Apps grouped in Start](docs/assets/v077/start-folder.png) | ![Bar position and auto-hide controls](docs/assets/v077/settings-bar.png) | ![Screenshot and text history](docs/assets/v077/clips-picture.png) |

[Explore eight app previews](https://iamo3.github.io/TBetter/#new) · [Release notes](https://github.com/iaMO3/TBetter/releases/tag/v0.7.20) · [Installation guide](https://iamo3.github.io/TBetter/guide.html)

### Performance on three displays · 0.7.6 and 0.7.7

| Measured on one Windows 11 PC | 0.7.6 | 0.7.7 |
|---|---:|---:|
| Idle CPU, whole machine basis | 0.00922% | **0.00380%** |
| Mean idle working set | 15.03 MiB | 15.15 MiB |
| Peak sampled idle working set | 15.96 MB | 15.96 MB |
| Median warm first-key response, all runs | 2.415 ms (48) | **2.390 ms (72)** |
| Median warm first-key response, matched retest | 2.270 ms | **2.235 ms** |

Idle measurements include the shell and recovery process with live glass and the 16 MB idle budget. The 0.7.7 run lasted 154 seconds. Revealing a hidden bar or pressing a modifier alone now keeps the idle allowance in place. Active panels can use more. Warm search measures time to an interactive results pane in isolated trials. The small timing differences fall within normal variation.

**845 tests passed** and three were skipped. [Read the method, individual runs and limitations](BENCHMARKS.md).

### Feature guide

This build incorporates the [upstream changes through version 0.7.1](https://github.com/fursonek/smooth/blob/0b93af734ee2cc3ff02f89d10e24eb874bd22107/CHANGELOG.md) alongside TBetter’s glass menus, workspace tools, icon cache and per-screen controls. Many additions are optional. Use **Find a setting** to locate them.

| Area | What you can do |
|---|---|
| **Bars and displays** | Put the bar on any edge of each screen. Arrange islands at the ends or in the middle, adjust the gap, reserve space for maximized windows or add a full-width glass strip. Set a different auto-hide rule per display. |
| **Start and search** | Group pins in folders, import Windows pins, browse All apps by letter and choose from three Start sizes and positions. Search desktop programs, Windows tools and files, use Everything if installed, set a custom web engine or type “today + 90”. Keep Windows Start if you prefer. |
| **Apps and windows** | See unread badges, copy progress and separate browser profiles. Drop a file on an app, pin shortcuts, open recent files, preview windows and switch virtual desktops. Filter Alt + Tab by screen, close windows from the switcher or use touch gestures. Leave tiling off for native resizing. |
| **Quick settings** | Choose tiles for projection, dark mode, airplane mode and night light. Connect paired speakers, forget a Wi-Fi network, manage removable drives and adjust brightness across supported monitors. Show percentages on sliders or enable volume feedback. |
| **Clock and activity** | Choose seconds, date format, keyboard language and battery indicators. The pill can show lock keys, audio output changes, download completion, reminders and song progress. Control playback on hover, follow synced lyrics or hide individual players. |
| **Notifications** | Choose a corner card or the pill, silence an app and control banners over fullscreen apps. The update fixes delayed notifications and routes supported Discord and Electron alerts to the relevant conversation. |
| **Clipboard and images** | Search saved text, pictures and files. Extract text from screenshots, show links as QR codes and preview colors. TBetter encrypts saved clipboard history on disk. Set retention and item limits in Privacy. |
| **Time and weather** | Open a month view from the clock, add a second calendar, set reminders 5–60 minutes ahead, run a stopwatch or extend a timer. See hourly weather, rain chances and the seven-day forecast. |
| **Hardware and usage** | Add GPU load, video memory or supported temperature readings. Choose a drive and network adapter, inspect resource use by process and check supported Bluetooth battery levels or the AK820 Pro receiver. See the latest shell-only idle memory sample in General. |
| **AI accounts** | View session and weekly limits together, switch between rings and numbers, and track multiple accounts. Supported integrations include Claude Code, Codex and T3 Code in WSL. Availability depends on local tools and account access. |
| **Appearance and access** | Tune shadow, radius, icon magnification, font and motion. Customize tray visibility, classic menu opacity and dock glow. TBetter follows Windows contrast themes and reduces effects in energy saver mode. |
| **Settings and languages** | Search settings, export or import them and reset a page or the whole configuration. Choose from 40 languages, with right-to-left layouts for Arabic and Persian, regional digits and additional calendar systems. |

## In motion

[![Preview of dock magnification and Start with demo content](docs/assets/tour.webp)](https://iamo3.github.io/TBetter/assets/launch.mp4)

The one-minute film combines app-rendered panels, example data and animated illustrations with an original score. [Download the 60 fps film](https://iamo3.github.io/TBetter/assets/launch.mp4). See [Benchmarks](BENCHMARKS.md) for measured timings.

<details>
<summary>Earlier releases, 0.7.0–0.7.6</summary>

## Faster Start search in 0.7.6

Start reuses a drawing surface between searches. With the RAM limit enabled, it can temporarily use up to 80 MiB of working set while you search. The selected 12 or 16 MB idle setting still applies after typing stops. See [the measurements and test conditions](BENCHMARKS.md).

## Matching hover corners in 0.7.5

Now Playing and the other single-button islands follow **Settings → Bar → Bar corner radius** when you hover. Start also prioritizes your first keystroke and uses cached app icons while larger images load.

## A 12 MB idle option in 0.7.4

Open **Settings → General**, turn on **Limit idle memory**, then choose **10 MB**, **12 MB** or **16 MB**. Existing settings carry over. If you used **Prefer low CPU**, your budget stays at 16 MB.

Try 12 MB for a quiet desktop. For music or video, 16 MB gives the visualizer more room and can reduce paging. The budget covers resident memory at rest across TBetter and its recovery process. Opening panels or typing can temporarily use more.

The 12 MB prototype averaged 0.0133% CPU at quiet idle on a three-monitor PC. A separate run with media activity averaged 0.0886%. [See conditions and limitations](BENCHMARKS.md).

## Faster Start and All apps in 0.7.3

Open **Start → All apps** and scroll, or select **A–Z** to jump to a letter. TBetter builds a local icon cache in the background. On later launches it can draw cached icons together on the first frame. New or changed apps can still take a moment to fill in. Custom icons take priority.

The cache uses up to 6 MiB of disk space. To rebuild it, quit TBetter, delete `%LOCALAPPDATA%\TBetter\cache\app-pictures-v1.bin` and reopen TBetter. [See the timing tests](BENCHMARKS.md).

## One taskbar per display in 0.7.2

Per-display taskbars arrived in 0.7.2. Select the display in **Settings → Bar** or **Islands**. Choose **Always** under **Auto-hide taskbar** for auto-hide, **When in the way** for overlap or **Never** to keep the bar visible during normal use.

This update also aligns the clock and date, skips unnecessary tray redraws and handles memory pressure in **Prefer low CPU** mode. [Performance measurements](BENCHMARKS.md)

## Faster controls in 0.7.1

Quick settings uses cached sound and power information and refreshes devices in the background. Settings pages, search and other panels temporarily share the same memory allowance while you interact. The resident memory limit returns when you stop. The dock still uses live glass and the same animation timings.

Drag the top of Settings to place it on another display. TBetter remembers where you left it. Choose a budget under **General → Limit idle memory**.

[![The new Gaming workspace with a neon sunset and animated driving scene](docs/assets/workspaces.jpg)](https://iamo3.github.io/TBetter/#sets)

Try the eight [workspace demos](https://iamo3.github.io/TBetter/#sets). The new previews use separate windows that preserve type and icon proportions. See the [test notes](BENCHMARKS.md) for measured response times and the idle memory trade-off.

## Desktop tools introduced in 0.7.0

[![Three windows returning to a saved layout](docs/assets/restore.jpg)](https://iamo3.github.io/TBetter/#workspaces)

Open **Desktop tools → Features** to hide unused tools or turn on download progress, online lyrics and idle updates. Those three background features start off. Design gallery can put a picture behind the glass. Windows + Alt + D brings the month, daily schedule and free time into one view.

| [Calendar](https://iamo3.github.io/TBetter/#everyday) | [Window switching](https://iamo3.github.io/TBetter/#switch) | [Glass finishes](https://iamo3.github.io/TBetter/#looks) |
| --- | --- | --- |
| ![Month and selected day](docs/assets/demos/6.jpg) | ![Window list](docs/assets/demos/13.jpg) | ![Design gallery](docs/assets/demos/21.jpg) |

</details>

## What’s inside

| Feature | What you can do |
| --- | --- |
| Dock edge glow | Open Appearance → Glass and drag Dock edge glow to 0% for a borderless dock. The default is 100%. The glass and menu settings stay independent. |
| Glass menus | Choose liquid glass, refraction, border, rounded hover, opacity and radius independently of the bar. Windows still handles menu actions and keyboard navigation. |
| Start and search | Type to rank apps immediately. Obsolete file searches are cancelled as you edit. |
| Pins | Keep matching windows grouped with an existing executable pin, including apps that report a Windows app ID. |
| Multiple monitors | Use the dock on each screen, choose which apps appear, and adjust how it hides. |
| Quick controls | Manage playback, volume, brightness and Wi-Fi from the dock. |
| Memory | Enable the resident RAM limit in General. Search temporarily gets more room to keep typing responsive. |

## Desktop tools

Right-click the dock and choose **Desktop tools**, or search Start for a tool by name. Press **F1** in a panel to edit the five tool letters. These shortcuts use TBetter’s Windows key handling. Preview mode leaves system keys alone.

| Shortcut | Action |
| --- | --- |
| Win + Alt + Shift + 1–9 | Save visible apps and positions into a slot. Saving again replaces that layout. |
| Win + Alt + 1–9 | Reopen a saved layout. Select a workspace name to add up to eight space-separated HTTPS links. |
| Win + Alt + 0 | Restore the previous session after enabling **Remember session**. |
| Win + Alt + N / T / D / M / C | Open notebooks, timer, calendar, reminders or calculator. |
| Ctrl + Alt + G / J / L | Toggle tiling, swap the active window or cycle layouts. |
| Alt + Tab | Switch windows. Choose Grid, Carousel, Ribbon, List, Map or Icons in **Design gallery**. |

The gallery offers 61 glass finishes and eight accent presets. Apply a finish globally or choose a panel first. The original cursor set remains active until you enable the optional 17-shape set. Choose Calm, Springy or Disable motion in Appearance.

### What stays on this PC

- **Workspaces** store launch identities, monitor coordinates, maximized state and any web links you add. Saving the previous session is optional. Restore is manual. Turn off tiling before restoring. A missing display falls back to the primary screen. Some apps ignore positioning, only open one window or require a manual sign-in. Their own session support determines which files and tabs return.
- **Notebooks** stores plain text in `%LOCALAPPDATA%\TBetter\Notebooks`. It saves after a typing pause or when leaving the panel. Use `# ` for a heading. Calculator tape stores up to 40 results. Automatic copying of notification codes is off by default and can replace your clipboard contents if enabled.
- **Free time** checks 08:00–20:00 for gaps of at least 15 minutes. Local appointments reserve 30 minutes. Try `Monthly rent tomorrow 15:00`. Daily, Weekly and Monthly prefixes schedule the following occurrence when TBetter is running at the due minute. Reminders can sound while TBetter is running. They cannot wake a sleeping PC.
- **Music** supports your own timed LRC files. Click the cover in Home for the expected filename and the local folder. Optional online lookup sends track details to LRCLIB when local timed lyrics are missing.
- **Downloads** checks partial files in the Windows Downloads folder and Steam manifests while the panel is open or when the optional dock ring is enabled. Disk allocation or paused transfers can distort estimates. Progress and time remaining require known totals and a changing byte count.

### Optional connections

- **Mail** reads up to 15 recent sender and subject headers on request. Use an IMAPS provider with app-password support on port 993 and Windows curl with IMAPS. Only enter a server you trust. Gmail, iCloud and Yahoo have host presets. The address and host are stored in local settings. The password is saved to Windows Credential Manager. Choose **Forget** to remove the saved account. Select a header for a limited plain-text preview. Rich mail may appear incomplete. OAuth-only accounts, composing and sending mail are unsupported.
- **Phone** needs [KDE Connect](https://kdeconnect.kde.org/download.html), a paired Android device and its command-line tools. Pair on your trusted network. KDE Connect handles incoming files. Share a file by full path or paste text and choose Send text. Notification actions, including quick replies, require qdbus and compatible actions from the phone app. Text passed to helper programs may be visible to local process monitors. Avoid sending secrets through these controls.
- **Call controls** separate Discord voice actions from Windows audio. Unavailable Discord actions stay disabled.



## Try it first

1. Download [TBetter.exe](https://github.com/iaMO3/TBetter/releases/download/v0.7.20/TBetter.exe) and the [SHA-256 checksum](https://github.com/iaMO3/TBetter/releases/download/v0.7.20/SHA256SUMS.txt).
2. In the download folder, open PowerShell. Compare the hash to the release checksum, then run the preview.

```powershell
Get-FileHash .\TBetter.exe -Algorithm SHA256
.\TBetter.exe --try
```

Preview mode keeps the ordinary Windows taskbar and disables native menu styling. Quit the preview before regular use.

| Command | Effect |
| --- | --- |
| `.\TBetter.exe` | Run normally. The default configuration replaces the Windows taskbar while TBetter runs. |
| `.\TBetter.exe --install` | Copy the program into the current user’s Programs folder, add a shortcut and start it. |
| `.\TBetter.exe --quit` | Quit TBetter and return to the Windows taskbar. |
| `.\TBetter.exe --restore` | Restore the Windows taskbar if it stays hidden after exit. |
| `.\TBetter.exe --uninstall` | Remove the installed copy. |

### Launch earlier at sign-in

After installing this release, review and run [Enable-EarlyStart.ps1](Enable-EarlyStart.ps1) from your own account. It replaces TBetter’s Run entry with a Task Scheduler logon trigger at normal user privileges. The recovery process starts before TBetter requests that Windows hide its taskbar. The trigger has zero configured delay. Windows can still show a brief flash of Explorer during startup.

Use the script’s `-Restore` option to switch to ordinary startup. Turning **Start with Windows** off removes early startup. Enabling it again uses ordinary startup.

### Turn on glass menus

Enable Windows transparency effects. Open **TBetter Settings → Appearance**, choose **Live** or **Frosted Glass** and turn on **Glass menus**. Enable **Liquid glass menus** for the colored edges. Try **65% opacity**, **67% refraction** and **8 px** corners. Increase opacity for stronger contrast. The [interactive preview](https://iamo3.github.io/TBetter/#studio) lets you try other values in a browser.

This option targets classic Windows popup menus. Protected windows, custom interfaces and already-layered menus may keep their original appearance. Turn off Glass menus to opt out. No Explorer restart is needed.

### Glass menu performance in 0.5.1

| Measured in TBetter, including its recovery helper | Before optimization | v0.5.1 |
| --- | ---: | ---: |
| Idle CPU | 0.0276% | 0.0209% |
| Idle resident RAM | 8.75 MB | 8.76 MB |
| CPU while repeatedly opening menus | 0.4162% | 0.3803% |
| Median time to apply glass | 23.52 ms | 14.32 ms |

Idle differences were small. Memory figures are working sets with the optional limit enabled, and exclude GPU memory. [Full comparison including glass off, private memory and limitations](BENCHMARKS.md).

## Build from source

Use stable Rust for Windows x64 MSVC with Visual Studio C++ Build Tools and the Windows SDK. From the checkout, run

```powershell
cargo test --workspace --locked
cargo build --release --locked -p tbetter-shell
.\target\release\TBetter.exe --try
```

The GitHub Pages site lives in [docs](docs). Its demo controls work locally and never change the desktop. The site loads no analytics or remote fonts. [Inter](docs/assets/Inter-OFL.txt) is bundled under the SIL Open Font License.

## Credits and license

Frosted Glass uses the [RustyFiles GPU shader](crates/frost/src/glass.hlsl) and renderer adapted from [RustyFiles](https://github.com/gelenmedya/rustyfiles/tree/349b89cda1886ec373d50d9aa7efba05949e6db0/crates/rf-glass) by Özer Güzel (gelenmedya), under the [MIT license](crates/frost/LICENSE-RustyFiles). Windows Graphics Capture supplies live frames on supported Windows 11 PCs. The renderer processes them locally on the GPU without saving or uploading them.

For classic menus, set opacity below 100% and raise refraction to see the curved edges. Modern WinUI menus and app-drawn menus keep their own appearance.

Based on [the upstream project at 0b93af7](https://github.com/fursonek/smooth/tree/0b93af734ee2cc3ff02f89d10e24eb874bd22107). Original credits belong to the upstream contributors. The TBetter changes are maintained by [iaMO3](https://github.com/iaMO3). See [changes](CHANGELOG.md) and the [GNU GPL v3.0 license](LICENSE). Windows and product icons shown in the interface belong to their respective owners.
