# Soon Player

<p align="center">
  <img src="player/assets/icons/soon-player-256.png" width="128" height="128" alt="Soon Player ink logo">
</p>

<p align="center">
  <a href="README.md">简体中文</a> · <strong>English</strong>
</p>

**Soon Player** (command `soon-player`) is a native, lightweight, focused cross-platform video & audio player.

The name comes from “Soon” and its Chinese homophone **瞬** (shùn): instant, fast; it also stands for being simple, focused, and opening a file and watching right away.  
The whole UI is drawn with Rust + `egui` / `winit` / `glutin` / OpenGL — **no Electron/Tauri/WebView, and no mpv uosc/Lua configuration is loaded**; `libmpv` is loaded dynamically and wrapped behind a replaceable `PlayerBackend` trait.

---

## Download

Get the latest builds from [GitHub Releases](https://github.com/NnnHU/soon-player/releases) (currently `v0.1.0`):

| Platform | Files | Notes |
| --- | --- | --- |
| Linux x86_64 | `soon-player-linux-x86_64.tar.gz`<br>`soon-player_0.1.0_amd64.deb` | The `.deb` declares a dependency on `libmpv2`; the `tar.gz` contains `install.sh` for a per-user install |
| Windows x86_64 | `soon-player-windows-x86_64.zip` | Portable ZIP, no installer. `v0.1.0` needs the official `mpv-2.dll` / `libmpv-2.dll` next to `soon-player.exe` or on `PATH`; `main` CI now bundles the official `libmpv-2.dll` automatically, so the next tagged release runs out of the box |
| macOS arm64 | `soon-player-macos.zip` | `Soon Player.app`; needs `libmpv.dylib` from the system or Homebrew |

> The Windows `.exe` embeds the ink icon and release builds have no console window; a message box appears if `libmpv` is missing.

---

## Highlights

- **Chinese ink-wash visuals**: a custom vector “瞬” ink logo, a procedural ink landscape background for the empty window, and a dry-brush ink ring around the center play button.
- **5 traditional Chinese ink color themes** (switch live, synced across windows, persisted atomically):
  - Songyan Ink (dark, default), Qinglv Landscape (dark), Xuan Paper (light), Yanzhi Night Rain (dark), Moonlit Porcelain (light).
- **14 UI languages**: the system language is detected on first launch; Simplified Chinese, Traditional Chinese, English, Japanese, Spanish, French, German, Portuguese, Russian, Italian, Turkish, Polish, Dutch and Indonesian are built in. Switch any time from Settings or the right-click menu (every string is checked against the bundled font for missing glyphs).
- **Native borderless interaction**: drag the video to move the window, click to play/pause, double-click for fullscreen, 8-direction edge resizing, always-on-top, high-contrast focus border.
- **Responsive controls**: the mouse wheel changes volume (5 per notch, max 200, unmutes automatically), `Shift` + wheel seeks precisely; dragging the seek bar previews on keyframes and lands exactly on release.
- **Multi-window & single-instance IPC**: one process manages several independent windows (`Ctrl+N`); running `soon-player video.mp4` again reuses the existing window (relative paths are resolved), `--new-window` forces a new window.
- **Music Mode (clean audio player)**: playing audio-only files (MP3, FLAC, WAV, OGG, M4A, AAC, OPUS, etc.) automatically hides the video canvas and shrinks into a compact ink-wash music bar; when a playlist mixes audio and video, it stays uniformly in Video Mode without bouncing back and forth; toggle manually any time via the bar button, context menu, or `Ctrl+M`.
- **Playlist & loop modes**: docks to the **right of the video viewport** in Video Mode (expanding the window without covering the video) and **below the main card** in Music Mode, dismissible via `×`, `Esc`, `L`, or the toggle button; dropping files on the main area plays immediately, dropping on the playlist appends without interrupting playback, and items can be reordered by mouse drag; supports persisted **Off / Loop All / Loop One** (`R`).
- **Full playback**: video/audio/subtitle track selection and disabling, external subtitles, chapters, speed, aspect ratio, rotation, audio/subtitle delay, screenshots with verified results, multi-file drag-and-drop (files dropped together within 1 s become a playlist), NVDEC / `hwdec=auto-safe` hardware decoding.
- **Customizable UI & session restore**: the modal Settings dialog (`F10` / `Ctrl+,` / Settings button) toggles individual controls, automatic Music Mode, and **Restore last playback & playlist** (enabled by default; saves the playlist, active item, and timestamp atomically to `session.json` on exit and resumes seamlessly on next launch); zero idle repaints while paused.

---

## Quick Start

### Linux (Ubuntu / Debian)

```bash
# Runtime only needs system libmpv.so.2 (no libmpv-dev)
sudo apt install mpv

# Build and install for the current user
cd player
./packaging/linux/install.sh
```

Then run:

```bash
soon-player                          # empty window; drop a video in
soon-player video.mp4                # play directly (reuses the existing window)
soon-player --new-window video2.mp4  # force a new window
```

Or launch **Soon Player** from the desktop / application list. To uninstall:

```bash
./player/packaging/linux/uninstall.sh          # remove program and icons (keeps settings)
./player/packaging/linux/uninstall.sh --purge  # also remove ~/.config/soon-player
```

### Windows / macOS

See the [build, system files & release guide (Chinese)](docs/BUILD_AND_RELEASE.md) and [detailed player manual (Chinese)](player/README.md).  
- **Windows**: unzip `soon-player-windows-x86_64.zip` and double-click `soon-player.exe`. `v0.1.0` needs the official `mpv-2.dll` (or `libmpv-2.dll`) next to the exe or on `PATH`; `main` CI now bundles the official `libmpv-2.dll` automatically, so the next tag works without setup. To build locally, run `packaging/windows/build.ps1 -LibmpvDll <path>`.
- **macOS**: install Homebrew `mpv` for `libmpv.dylib` (or pass `LIBMPV_DYLIB` when building the bundle locally).

---

## Shortcuts & Mouse

| Input | Action |
| --- | --- |
| `Space` / click video | Play / pause (play at end of file restarts from the beginning) |
| `←` / `→` | Seek back / forward 5 s (`Shift` 1 s, `Ctrl`/`Cmd` 60 s, exact) |
| Mouse wheel / `↑` `↓` | Volume (wheel: 5 per notch; keys: 2 per step; max 200) |
| `Shift` + mouse wheel | Seek back / forward 5 s |
| `M` | Mute / unmute |
| `[` / `]` / `Backspace` | Slower / faster / reset to 1.0x |
| `PgUp` / `PgDn` | Previous / next playlist entry |
| `L` / `R` | Toggle playlist drawer / cycle loop mode (Off → All → One) |
| `Ctrl`/`Cmd` + `M` | Toggle Music Mode / Video Mode |
| `F` / `Enter` / `F11` / double-click / middle-click | Toggle fullscreen (`Esc` exits) |
| `F5` | Screenshot to `Pictures/soon-player-<epoch_ms>.png` |
| `Ctrl`/`Cmd` + `O` / `N` / `W` / `T` | Open file / new window / close window / always on top |
| `F10` / `Ctrl`/`Cmd` + `,` | Open or close Settings |
| Drag video / drag title bar / 8 px window edge | Move window / 8-direction resize |
| `Q` | Quit all windows |

---

## Project Layout & System Files

```text
soon/
├── README.md                      # Simplified Chinese homepage
├── README.en.md                   # English homepage (this file)
├── LICENSE                        # MIT license
├── docs/
│   ├── ARCHITECTURE.md            # modules, libmpv threading contract, themes/14 languages, backend swap
│   └── BUILD_AND_RELEASE.md       # three-platform builds, system paths, GitHub release guide
├── .github/workflows/build.yml    # CI: Linux/Windows build+test+package (+.deb, bundled Windows libmpv-2.dll); separate macOS job; tag releases
└── player/                        # Rust source, icons, packaging and tools
    ├── Cargo.toml
    ├── build.rs                   # embeds .ico into the Windows .exe at build time
    ├── README.md                  # detailed manual and test history (Chinese)
    ├── src/                       # handwritten Rust source (4,696 lines)
    ├── assets/                    # bundled font, 14-language strings (i18n/locales.json), ink icon assets
    ├── packaging/                 # linux / windows / macos packaging and install/uninstall scripts
    └── tools/                     # line-count check, startup benchmark, icon generator
```

Linux file locations for a per-user install:

| Purpose | Path |
| --- | --- |
| Binary | `~/.local/bin/soon-player` |
| Desktop launcher | `~/.local/share/applications/soon-player.desktop` (optional `~/Desktop/Soon Player.desktop`) |
| Icons | `~/.local/share/icons/hicolor/{scalable,256x256,512x512}/apps/soon-player.{svg,png}` |
| Settings | `~/.config/soon-player/settings.json` (and `session.json`; `$XDG_CONFIG_HOME` takes priority) |
| Single-instance socket | `$XDG_RUNTIME_DIR/soon-player-$USER.sock` (mode `0600`) |
| Screenshots | `~/Pictures/soon-player-<epoch_ms>.png` |

---

## Measured Performance & Code Size

Environment: Ubuntu 24.04 X11, NVIDIA GTX 1070, 1080p H.264.

| Metric | mpv + uosc (baseline) | Soon Player |
| --- | ---: | ---: |
| Cold first frame | ~580 ms | **370–430 ms** (~1.4–1.6×) |
| Process wall (start → first frame → exit) | ~2141 ms | **~841 ms** (~2.5×) |
| Window appears | — | **~25–30 ms** |
| Re-open (single-instance hand-off) | — | **2–4 ms** (excludes server-side load/decode) |
| Handwritten code | 11,111 lines | **4,696 lines (42.3%, −57.7%)** |

> Note: the cold first frame is bound by the inherent libmpv + OpenGL initialisation cost and did not reach 2×; this is reported honestly rather than inflated.

---

## Platform Status & Further Reading

- **Linux X11**: built, tested and installed on this machine.
- **Windows**: cross `cargo check` passes; CI builds, tests and packages a portable ZIP; validated on a real Windows machine for compilation, 11 unit tests and `--hidden` headless start (libmpv / OpenGL 3.3 / Named Pipe); **visible-window playback interaction still awaits real-machine validation**.
- **macOS**: cross `cargo check` passes; CI builds, tests and packages `Soon Player.app` (arm64); **not yet validated on a real Mac**.

Further reading (Chinese):
- [Architecture & development notes](docs/ARCHITECTURE.md)
- [Build, system files & GitHub release guide](docs/BUILD_AND_RELEASE.md)
- [Detailed player manual](player/README.md)

---

## License (MIT)

The source code and original ink icons are released under the **[MIT License](LICENSE)** — free to use, modify, distribute and sell, as long as the copyright and permission notice are kept.

Third-party notes:
- The bundled font `player/assets/fonts/DroidSansFallbackFull.ttf` is under the Apache License 2.0 (see [LICENSE-DroidSansFallback.txt](player/assets/fonts/LICENSE-DroidSansFallback.txt)).
- `libmpv` is loaded dynamically at runtime and is not statically linked; the target system or the user provides it under its own license.
- Windows CI portable packages include the official `shinchiro/mpv-winbuild-cmake` `libmpv-2.dll` together with its `LICENSE.txt` / `THIRD_PARTY_LICENSES.txt`.
