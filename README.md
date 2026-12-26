<p align="center"><a href="https://iamo3.github.io/Smooth-Enhanced/"><img src="docs/assets/cover.webp" width="100%" alt="Smooth Enhanced. A floating glass dock with media, apps and quick settings on Windows 11."></a></p>

<p align="center">
  <a href="https://github.com/iaMO3/Smooth-Enhanced/releases/download/v0.5.1/smooth.exe"><b>Download for Windows x64</b></a>　·　
  <a href="https://iamo3.github.io/Smooth-Enhanced/">Explore the website</a>　·　
  <a href="https://iamo3.github.io/Smooth-Enhanced/assets/smooth.mp4">Watch the 28-second film</a>　·　
  <a href="https://iamo3.github.io/Smooth-Enhanced/#studio">Try the glass lab</a>
</p>

# Smooth Enhanced

A Windows 11 shell written in Rust. Keep Start, media, quick settings and your running apps on a floating dock, with live glass that follows what’s behind it. Use it across landscape and portrait screens while Windows handles resizing and snapping.

**v0.5.1** is an experimental, unsigned x64 release. This independent fork builds on [Smooth by fursonek and contributors](https://github.com/fursonek/smooth). It shares Smooth’s settings directory and installation path. Back up `%LOCALAPPDATA%\Smooth` and quit any other copy before switching.

## In motion

[![Preview of dock magnification and Start with demo content](docs/assets/tour.webp)](https://iamo3.github.io/Smooth-Enhanced/assets/smooth.mp4)

The silent film combines app-rendered views, example data and animated illustrations. It’s a feature tour. See [Benchmarks](BENCHMARKS.md) for measured timings.

## What’s inside

| Feature | What you can do |
| --- | --- |
| Glass menus | Adjust opacity from 60–100% and corner radius from 0–18 px independently of the bar. Windows still handles menu actions and keyboard navigation. |
| Start and search | Type to rank apps immediately. Obsolete file searches are cancelled as you edit. |
| Pins | Keep matching windows grouped with an existing executable pin, including apps that report a Windows app ID. |
| Multiple monitors | Use the dock on each screen, choose which apps appear, and adjust how it hides. |
| Quick controls | Manage playback, volume, brightness and Wi-Fi from the dock. |
| Memory | Enable the resident RAM limit in General. Search temporarily gets more room to keep typing responsive. |

## Try it first

1. Download [smooth.exe](https://github.com/iaMO3/Smooth-Enhanced/releases/download/v0.5.1/smooth.exe) and the [SHA-256 checksum](https://github.com/iaMO3/Smooth-Enhanced/releases/download/v0.5.1/SHA256SUMS.txt).
2. In the download folder, open PowerShell. Compare the hash to the release checksum, then run the preview.

```powershell
Get-FileHash .\smooth.exe -Algorithm SHA256
.\smooth.exe --try
```

Preview mode keeps the ordinary Windows taskbar and disables native menu styling. Quit the preview before regular use.

| Command | Effect |
| --- | --- |
| `.\smooth.exe` | Run normally. The default configuration replaces the Windows taskbar while Smooth runs. |
| `.\smooth.exe --install` | Copy the program into the current user’s Programs folder, add a shortcut and start it. |
| `.\smooth.exe --quit` | Quit Smooth and return to the Windows taskbar. |
| `.\smooth.exe --restore` | Restore the Windows taskbar if it stays hidden after exit. |
| `.\smooth.exe --uninstall` | Remove the installed copy. |

### Turn on glass menus

Enable Windows transparency effects. Open **Smooth Settings → Appearance**, choose **Live** and turn on **Glass menus**. Start with **82% opacity** and **10 px** corners. The [interactive preview](https://iamo3.github.io/Smooth-Enhanced/#studio) lets you try other values in a browser.

This option targets classic Windows popup menus. Protected windows, custom interfaces and already-layered menus may keep their original appearance. Turn off Glass menus to opt out. No Explorer restart is needed.

### Performance on one three-display PC

| Measured in Smooth, including its recovery helper | Before optimization | v0.5.1 |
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
cargo build --release --locked -p smooth-shell
.\target\release\smooth.exe --try
```

The GitHub Pages site lives in [docs](docs). Its demo controls work locally and never change the desktop. The site loads no analytics or remote fonts.

## Credits and license

Based on [fursonek/smooth at 54532c4](https://github.com/fursonek/smooth/tree/54532c464760170e32c128003fa35e560bff170e). Original credits belong to the Smooth contributors. The Enhanced changes are maintained by [iaMO3](https://github.com/iaMO3). See [changes](CHANGELOG.md) and the [GNU GPL v3.0 license](LICENSE). Windows and product icons shown in the interface belong to their respective owners.
