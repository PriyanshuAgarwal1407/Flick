<p align="center">
  <img src="packages/brand/flick.png" width="128" alt="Flick">
</p>

<h1 align="center">Flick</h1>

<p align="center">
  A personal <strong>local</strong> desktop video player.<br>
  Built by <strong>Priyanshu Agarwal</strong> in Rust with
  <a href="https://crates.io/crates/gpui">GPUI</a>,
  <a href="https://mpv.io">libmpv</a>, and
  <a href="https://cpui.io/icons/">cpui-icons</a>.
</p>

<p align="center">
  <a href="https://priyanshuagarwal1407.github.io/Flick/">Website</a>
  ·
  <a href="https://github.com/PriyanshuAgarwal1407/Flick/releases/latest">Download</a>
  ·
  <a href="https://github.com/PriyanshuAgarwal1407/Flick">Source</a>
</p>

<p align="center">
  <code>main</code> is library + playback only.
  Torrents, yt-dlp, torrent search, and OpenSubtitles online search live on
  <code>archive/full-features</code>
  (<a href="docs/RESTORE_FULL_FEATURES.md">restore guide</a>).
</p>

## Features

- **Video player** — GPU playback via libmpv: local subtitles, chapters, speed control, A–B loops, equalizer, sleep timer, bookmarks, recording, video/audio adjustments, picture-in-picture, and resume / continue watching.
- **Shortcuts** — Rebindable keys (Flick, mpv, or VLC presets). Preferred 2× boost with `G`; next bookmark with `Ctrl+J`.
- **Seek gestures** — Double-click left/right on the picture to seek (with ripples); center toggles fullscreen.
- **Library** — Local library with natural episode ordering, drag-and-drop import or play, and a command palette (`Ctrl+K` / `⌘K`).
- **Network streams** — Paste RTSP, RTMP, FTP, and other libmpv-supported URLs to play without adding them to the library.

## Requirements

- [Rust](https://rust-lang.org/tools/install/) **1.99.0** (pinned in `rust-toolchain.toml`)
- **libmpv** shared library next to the app (or `FLICK_MPV_LIBRARY` set to its path)
  - Windows: `libmpv-2.dll`
  - macOS / Linux: system `libmpv` / `mpv`
- **Windows packaging:** [Inno Setup 6](https://jrsoftware.org/isinfo.php) for `Flick-Setup-*-x64.exe` (`winget install JRSoftware.InnoSetup`)

## Download

| Asset | What you get |
| --- | --- |
| **`Flick-Setup-1.0.0-x64.exe`** | Recommended. Setup wizard, Start Menu shortcut, uninstall via Settings → Apps |
| **`Flick-1.0.0-win-x64.zip`** | Portable folder — run `flick.exe` next to `libmpv-2.dll` |

Get them from [Releases](https://github.com/PriyanshuAgarwal1407/Flick/releases/latest) or the [website](https://priyanshuagarwal1407.github.io/Flick/#download).

Pushing a `v*.*.*` tag runs [.github/workflows/release.yml](.github/workflows/release.yml) and uploads both assets. The product site in `site/` deploys to GitHub Pages via [.github/workflows/pages.yml](.github/workflows/pages.yml).

### Windows: “Unknown Publisher” / SmartScreen

The Setup and portable builds are **not code-signed** yet. Windows may show:

> The publisher could not be verified. Are you sure you want to run this software?

That is expected for an unsigned `exe`. If you downloaded it from this repo’s Releases (or the website links that point there), choose **Run**. SmartScreen may also ask for “More info” → “Run anyway” the first time.

Removing that warning for everyone requires a paid Authenticode certificate (or Azure Trusted Signing) and signing the installer in CI. Until then, treat the official GitHub Release assets as the source of truth.

## Build from source

```sh
cargo run --package flick
```

### Windows: fetch libmpv

```sh
node scripts/fetch-libmpv.mjs
```

That downloads LGPL `libmpv-2.dll` into `vendor/libmpv/`.

### Windows: Setup installer + portable folder

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
```

That builds `packages/brand/flick.ico` from `packages/brand/flick.png` (if needed), embeds it in the PE, writes `dist/flick-win-x64/`, and compiles a real Windows installer:

- **`dist/Flick-Setup-1.0.0-x64.exe`** — Setup wizard. Installs Flick, Start Menu shortcut, optional Desktop icon. **Uninstall** from Settings → Apps or Start Menu → Uninstall Flick.
- `dist/flick-win-x64/` portable folder:
  - `flick.exe` (with brand icon)
  - `libmpv-2.dll`
  - `LICENSE.LGPL` (libmpv)
  - `Install.bat` / `Uninstall.bat` (script fallback)
  - `INSTALL.txt`

**Install (recommended):** double-click `Flick-Setup-*-x64.exe`. Accept the Windows “Unknown Publisher” prompt if shown (see above). No admin for per-user install; elevate the wizard for all users (Program Files).

**Portable:** run `dist/flick-win-x64/flick.exe` from that folder so the DLL loads beside the exe.

**Script install (fallback):** double-click `Install.bat`. Copies to `%LOCALAPPDATA%\Programs\Flick`, Start Menu + Desktop shortcuts, Settings → Apps uninstall.

**Uninstall:** Settings → Apps → Flick, or Start Menu → Uninstall Flick.

> Windows cannot use a PNG as the file icon. The packager embeds `packages/brand/flick.ico` into the PE.

## License

[MIT](LICENSE) — Copyright (c) 2026 Priyanshu Agarwal.

Vendored libmpv remains under LGPL (see `LICENSE.LGPL` next to the DLL when packaged).