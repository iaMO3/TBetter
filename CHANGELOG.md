# Enhanced releases

## Smooth Enhanced 0.5.1

- Add live glass to supported classic Windows menus and submenus. Adjust opacity and radius in Appearance.
- Reuse up to two glass surfaces for rapid reopenings. In the three-screen benchmark the median time to apply glass fell from 23.52 ms to 14.32 ms.
- Group a running app with its pinned executable when Windows reports a separate app ID.
- Keep Start responsive with precomputed search data and temporary memory headroom.
- Point the release checker to the Enhanced repository.

Download **smooth.exe** for Windows 11 x64. This is an unsigned build. Compare its SHA-256 against **SHA256SUMS.txt**. Try it with `./smooth.exe --try` before using it as your taskbar. Native glass menus require normal mode. Smooth Enhanced shares the original Smooth configuration and installation location.

[Website](https://iamo3.github.io/Smooth-Enhanced/) · [Silent film](https://iamo3.github.io/Smooth-Enhanced/assets/smooth.mp4) · [Measurements](https://github.com/iaMO3/Smooth-Enhanced/blob/main/BENCHMARKS.md)

Derived from [Smooth](https://github.com/fursonek/smooth) under GPL-3.0-only.

### Source history

Modified 26 December 2026 by iaMO3 and based on the upstream Smooth 0.5.0 development tree at 54532c4. The Enhanced branch also adjusts the dock layout, media controls, device readings, live overlays, window sizing and optional account meters. [Earlier changes](https://github.com/fursonek/smooth/blob/54532c464760170e32c128003fa35e560bff170e/CHANGELOG.md).
