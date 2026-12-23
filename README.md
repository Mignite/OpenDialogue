# OpenDialogue

![Rust](https://img.shields.io/badge/Rust-1.88%2B-CE422B?logo=rust)
![egui](https://img.shields.io/badge/egui-0.33-2D8C6A)
![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-lightgrey)
![License MIT](https://img.shields.io/badge/License-MIT-green)
[![Latest release](https://img.shields.io/github/v/release/Mignite/OpenDialogue)](https://github.com/Mignite/OpenDialogue/releases)

**A visual subtitle editor for multi-speaker videos.** Import subtitles, give every speaker a color and a lane on the timeline, then export clean SRT, styled ASS or JSON.

![OpenDialogue editor: video preview, subtitle list and multi-speaker timeline](docs/readme/editor.png)

OpenDialogue is a native desktop app for Windows and Linux: no web view and no browser engine underneath. The interface is egui/eframe, video is decoded with libmpv and subtitles are rasterized with libass, so the preview is the same ASS you export.

## Features

- **Speaker timeline**: real clips per speaker, stacked overlaps, multi-selection, drag with snapping and edge trimming.
- **Waveform** from the video's audio RMS, with zoom and a time ruler.
- **Built-in player** (libmpv): play/pause, seek, 0.5x–2x speed, loop, audio track selection, volume and mute.
- **Editing**: text bar under the video, split at the playhead, undo/redo, and search/filter in the subtitle list.
- **ASS styles per preset with a real preview**: font, size, color, outline, shadow, bold and italic. What you see is what gets exported.
- **Speaker identity colors** for the UI only (lane and chip); they never leak into the render or the export.
- **English and Spanish UI**, configurable shortcuts and a preferences dialog.
- **Persistence**: project file (`.cdp`), layout and shortcuts, plus a recovery copy of unsaved work.

![Style presets with live preview](docs/readme/estilos.png)

## Install

Download the latest build from [Releases](https://github.com/Mignite/OpenDialogue/releases).

### Windows

- **Installer**: `OpenDialogue-<version>-win-x64-setup.exe`
- **Portable**: `OpenDialogue-<version>-win-x64.zip`

### Linux

- **Flatpak**: `OpenDialogue-<version>-linux-x86_64.flatpak`

```bash
flatpak install --user OpenDialogue-<version>-linux-x86_64.flatpak
flatpak run com.migue.opendialogue
```

## Quick start

1. **Open a video** with *Open video* or drag it onto the window.
2. **Import subtitles**: SRT, ASS, a diarized SRT (`[Speaker N]` tags) or auto-subs (SRT plus a speaker-turns TXT). Speakers are created from the file.
3. **Edit on the timeline**: assign speakers, fix timings, split or merge lines, and style each speaker.
4. **Export** from the Export menu: SRT (clean text), ASS (styled) or JSON.

Press `?` inside the app for the full shortcut list.

## Supported formats

| | Import | Export |
|---|---|---|
| Subtitles | SRT, ASS, diarized SRT, auto-subs (SRT + TXT) | SRT, ASS, JSON |
| Video | Anything libmpv can play (MP4, MKV, MOV, AVI, WebM, …) | — |
| Project | `.cdp` | `.cdp` |

## Getting help

- **Inside the app**: press `?` for shortcuts; the status bar explains most actions and errors.
- **Bugs, questions and feature ideas**: [open an issue](https://github.com/Mignite/OpenDialogue/issues).

When reporting a bug, please include:

- the OpenDialogue version (Help → About) and your OS;
- what you did, what you expected and what happened;
- a screenshot if the problem is visual;
- the project file (`.cdp`) or a short clip, if you can share it.

On Windows release builds the app writes errors and panics to
`%APPDATA%\RustyOpenDialogue\errores.log`; attaching it helps a lot.

## Build from source

### Requirements

**Windows**

- Rust 1.88+ with the MSVC toolchain and *Visual Studio Build Tools* (C++ workload).
- libass from vcpkg: `vcpkg install libass:x64-windows`, then add
  `%VCPKG_ROOT%\installed\x64-windows\bin` to `PATH`.
- `third_party/mpv/` ships `mpv.lib` and `mpv.def`. The DLL (`libmpv-2.dll`, ~116 MB)
  is **not** in the repo: the CI downloads it from the
  [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases)
  release. Locally, put `libmpv-2.dll` in `third_party/mpv/` (from the
  `mpv-dev-x86_64-*.7z` package of the same release).

**Linux (tested on Ubuntu in CI)**

```bash
sudo apt-get install libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev \
  libxrandr-dev libxi-dev libxcursor-dev libmpv-dev ffmpeg
```

On Arch-based distros (CachyOS, Arch): `sudo pacman -S mpv ffmpeg libxkbcommon wayland libx11 libxcb libxrandr libxi libxcursor`.

### Build and run

```bash
cargo build --release
cargo run -p rod-app
```

### Tests

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
# Performance gate with 543 lines (8 ms/frame target):
cargo test --release -p rod-app --test rendimiento
```

The 8 ms gate measures wall time: on a laptop with the CPU governor on
`powersave` (1 GHz) it reports 9–11 ms and fails even if the code did not change.
Set the CPU to a high frequency first (`powerprofilesctl set performance`). The
debug run is only a sanity check (500 ms), not a 60 fps measurement.

Most tests need no external files. The ones that exercise the player use the
synthetic clip in `testdata/`; on Linux the CI generates it with `ffmpeg` first.
Tests open mpv with null audio output (`ao=null`), while the app uses the system
output, so on Linux you need PipeWire/ALSA to hear the video.

## Architecture

| Layer | Technology |
|---|---|
| UI | egui 0.33 + eframe 0.33 (wgpu) |
| Video | libmpv via `libmpv2`, frame composited on the GPU |
| Subtitles | libass through a small FFI crate (`rod-subs`) |
| Audio | `symphonia` for the waveform analysis |
| Model | `rod-core` (project, speakers, captions, ASS, recovery) |

The workspace ships four crates: `rod-core`, `rod-subs`, `rod-player` and
`rod-app`. General concerns (decoding, syncing, rasterizing ASS) live in
reusable crates; the editor's own semantics (overlaps, audio islands, editing
model) are implemented here.

OpenDialogue 2.0 is a native Rust rewrite of the original Tauri app. There is no
WebView, React or Tauri left: the interface is native egui/eframe, video is
decoded by libmpv and subtitles are rasterized by libass. `RustyDialogue` was the
working name during the rewrite; the product name is **OpenDialogue**.

## Contributing

Issues and pull requests are welcome. Before sending a PR, run:

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

## About this project

OpenDialogue is built with intensive LLM assistance for architecture,
implementation and debugging. The author, a first-semester Systems Engineering
student, understands the overall design but is still studying much of the code
line by line. It is published honestly as a learning project; issues and PRs
that point out confusing or improvable code are especially welcome.

## License

MIT — see [LICENSE](LICENSE). Copyright (c) 2026 Migue Echeverri.
