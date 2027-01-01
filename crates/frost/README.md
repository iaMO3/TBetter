# Frosted Glass

The shader, D3D11 renderer, shader build script, Windows capture interface declarations and optical presets are adapted from [RustyFiles rf-glass at 349b89c](https://github.com/gelenmedya/rustyfiles/tree/349b89cda1886ec373d50d9aa7efba05949e6db0/crates/rf-glass). The [MIT notice](LICENSE-RustyFiles) applies.

On 0.7.20, monitors share one hardware graphics device. Adjacent islands share a full-resolution blur pyramid while retaining independent lenses. The renderer copies each frame into a monitor texture and releases the capture buffer before presenting.

TBetter uses one session per visible monitor and one composition swap chain per island or panel. The capture session excludes the display overlay. On Windows versions that cannot offer session-local exclusion or borderless capture, the window keeps its compositor backdrop. The renderer never changes global window capture affinity.

The renderer releases the capture session, texture pyramid and swap chains on hide. A short device cache makes repeated reveals cheaper. Only the graphics device and compiled shader resources stay warm for six seconds.

Classic Windows popups share a display's capture session with the dock. The session excludes each participating popup and its glass host so the shader sees the desktop beneath them. If Windows refuses the exclusion, the menu keeps its compositor backdrop. Fully opaque menus do not request a GPU pane.
