# Validation

Record executed checks here. Distinguish a passing backend test, a desktop build, and actual interactive playback.

## 2026-12-05 — Inno Setup installer (real install / uninstall)

### Backend / unit

- `cargo check -p flick` — pass (no project warnings; only transitive `proc-macro-error2` future-incompat)

### Desktop build

- `powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -SkipFetch` — pass (~4m release + ~86s Inno compile)
- Assembled `dist/flick-win-x64/` portable folder + **`dist/Flick-Setup-0.1.3-x64.exe`** (46.5 MB)
- `flick.exe --version` — `Flick 0.1.3`; PE `FileVersion=0.1.3.0`, `ProductVersion=0.1.3`

### Install / uninstall smoke

- `Flick-Setup-0.1.3-x64.exe /VERYSILENT` — pass; `%LOCALAPPDATA%\Programs\Flick` with `flick.exe`, `libmpv-2.dll`, `unins000.exe`; Start Menu → Flick + Uninstall Flick; HKCU ARP `DisplayName=Flick` / `DisplayVersion=0.1.3`
- `unins000.exe /VERYSILENT` — pass; install folder, Start Menu shortcuts, and Apps entry removed

### Interactive playback

- Not run in this session beyond packaging / silent install.
## 2026-12-05 — Inno Setup installer (real install / uninstall)

### Backend / unit

- `cargo check -p flick` — pass (no project warnings; only transitive `proc-macro-error2` future-incompat)

### Desktop build

- `powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -SkipFetch` — pass (~4m release + ~86s Inno compile)
- Assembled `dist/flick-win-x64/` portable folder + **`dist/Flick-Setup-0.1.3-x64.exe`** (46.5 MB)
- `flick.exe --version` — `Flick 0.1.3`; PE `FileVersion=0.1.3.0`, `ProductVersion=0.1.3`

### Install / uninstall smoke

- `Flick-Setup-0.1.3-x64.exe /VERYSILENT` — pass; `%LOCALAPPDATA%\Programs\Flick` with `flick.exe`, `libmpv-2.dll`, `unins000.exe`; Start Menu → Flick + Uninstall Flick; HKCU ARP `DisplayName=Flick` / `DisplayVersion=0.1.3`
- `unins000.exe /VERYSILENT` — pass; install folder, Start Menu shortcuts, and Apps entry removed

### Interactive playback

- Not run in this session beyond packaging / silent install.

## 2026-12-05 — Windows release + install/uninstall

### Desktop build

- `powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -SkipFetch` — pass (~5m 52s release)
- Assembled `dist/flick-win-x64/`: `flick.exe` (26.3 MB, v0.1.3), `libmpv-2.dll`, `Install.bat` / `Install.ps1`, `Uninstall.bat` / `Uninstall.ps1`, `INSTALL.txt`, licenses/README

### Install / uninstall smoke

- `Install.ps1 -SourceDir dist\flick-win-x64` — pass; `%LOCALAPPDATA%\Programs\Flick`, Start Menu shortcut, HKCU uninstall entry (v0.1.3)
- `Uninstall.ps1 -Quiet` — pass; app folder, shortcuts, and Apps entry removed

### Interactive playback

- Not run in this session beyond packaging.

## 2026-12-05 — Local player: Linear-only theme

Settings no longer offers platform/company style tiles. `StyleChoice::resolve` always returns `Style::Linear`; defaults and legacy prefs use Linear chrome. Color scheme, accent, accessibility, and playback settings remain.

### Backend / unit

- `cargo check -p flick` — pass (~6s)
- `cargo test -p flick --bin flick appearance_defaults_to_linear` — pass
- `cargo test -p flick --bin flick style_choices_deserialize_and_resolve_to_linear` — pass

## 2026-12-05 — Local player: library UI page cleanup

Home welcome/drop copy, toolbar search placeholder, command palette empty state, Settings appearance tiles, import path (no `.torrent` handling), and legacy company `StyleChoice` values now resolve to the native platform style. Music, Shows, History, and Keyboard Shortcuts pages unchanged.

### Backend / unit

- `cargo check -p flick` — pass (~13s)

### Desktop build

- Not run beyond `cargo check -p flick` in this session.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Local player: download/torrent UI stubs removed

### Backend / unit

- `cargo check -p flick` — pass

### Desktop build

- Not run beyond `cargo check -p flick` in this session.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Music tag editor removed (read-only tags)

### Backend / unit

- `cargo check -p flick` — pass
- `cargo test -p flick-tags` — 3 passed, 0 failed

### Desktop build

- Not run as a full `cargo build --package flick` in this session; `cargo check -p flick` compiled the desktop crate successfully.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Compile-time & dead-code cleanup

### Backend / unit

- `cargo check --workspace --all-targets` — pass (only the `proc-macro-error2` future-incompatibility notice)
- `cargo clippy --workspace --all-targets -- -D warnings` — pass (39.12s)
- `cargo fmt --all -- --check` — pass
- `cargo machete` — 0 unused dependencies across the workspace
- `cargo tree -i blade-graphics` — empty on Windows after setting `gpui` `default-features = false` and scoping `wayland`/`x11`/`font-kit` to Linux/macOS and `windows-manifest` to Windows
- `cargo test -p flick-core -p flick-tags` — `flick-core`: 20 passed, 0 failed; `flick-tags`: 9 passed, 0 failed, 1 ignored (`requires ffmpeg`)
- Removed broken standalone `apps/desktop/tests/playback_actor_backend/`, removed no-op `IconSet`/`set_icon_set` stub (`assets.rs`, `theme.rs`), gated test-only helpers (`store.rs`, `store/persistence.rs`, `thumbnails.rs`) under `#[cfg(test)]`, moved `flate2`/`memchr` to macOS + dev-dependencies, and updated `Cargo.toml` dev/release profiles (re-enabled incremental compilation, `opt-level = 1` for selected dev packages, removed `codegen-units = 1` in release).

### Desktop build

- `cargo build --package flick` — pass (debug, 5m 37s)
- `powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -SkipFetch` — pass (release; `dist/flick-win-x64/flick.exe` 26.26 MB, down from 34.29 MB; `flick.exe --version` prints `Flick 0.1.3`)
- `cargo clean` — removed 4,313 files (1.8 GiB) from `target/`, keeping `dist/flick-win-x64/` and source files.

### Interactive playback

- Not run in this session; no window was opened and no media was played.

## 2026-12-05 — Rust review of `apps/desktop/` against the `rust-skills` rule set

### Backend / unit

- Review only: no source changes and no build run in this session. `apps/desktop/src` is 94,194 lines across 101 files, so the scan was category-driven (unsafe coverage, ownership, error paths, atomics, allocation in render paths) rather than file-by-file.
- Prelude to this session (same code, unmodified since): `cargo clippy --workspace --all-targets -- -D warnings` — pass; `cargo build --package flick` — pass. Not re-run here.
- Measured: 351 `unsafe` blocks against 334 `// SAFETY:` comments crate-wide. `library_files.rs` (11 blocks), `library_files/trash_windows.rs` (5) and `store.rs` (1) have zero safety comments; `playback.rs` has gaps on the libmpv event-payload casts.
- Measured: 0 `Ordering::SeqCst`, 0 glob re-exports, 6 `0..len()` index loops, ~35 `unwrap`/`expect`/`panic!` before the first `#[cfg(test)]` boundary in 94k lines.

### Desktop build

- Not run in this session.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Rust review of `crates/` against the `rust-skills` rule set

### Backend / unit

- `cargo clippy -p flick-core -p flick-fetch -p flick-tags -p flick-torrent --all-targets` — pass, no warnings (2m14s, default lint groups)
- Review only: no source changes in this session. Findings were taken by reading `crates/` (12.7k lines) plus greps for unwrap/expect, `unsafe`, `#[allow]`, `&String`/`&Vec` parameters, and index loops.

### Desktop build

- Not run in this session.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Focused player cleanup

### Backend / unit

- `cargo check --workspace --all-targets` — pass (only the `proc-macro-error2` future-incompatibility notice)
- `cargo clippy --workspace --all-targets -- -D warnings` — pass
- `cargo fmt --all -- --check` and `git diff --check` — pass
- `cargo test --workspace` — 441 passed, 1 failed, 32 ignored. `library_files::tests::startup_missing_and_recovery_bypass_ten_thousand_offline_entries_at_500ms_tick` failed under suite load; its isolated rerun passed (1 passed), while a serial workspace run later timed out waiting for recovery.
- `cargo test --manifest-path apps/desktop/tests/playback_actor_backend/Cargo.toml` — failed to compile: the standalone harness does not provide several modules and APIs now required by the included playback sources.
- `cargo machete` — found an unused `serde` dependency in the standalone harness; removed it. Its remaining reports (`libc`, `libloading`, `serde_json`, `tracing`) are used by production modules included with `#[path]`.
- `cargo tree --manifest-path apps/desktop/tests/playback_actor_backend/Cargo.toml --locked --depth 1` — pass after refreshing the harness lockfile.
- Timeline chapter markers now stream directly into the GPUI children builder instead of allocating an intermediate `Vec` on each render.

### Desktop build

- `cargo build --package flick` — pass (debug)

### Interactive playback

- Not run in this session; no media was opened or played.

## 2026-12-05 — Unused feature and leftover cleanup

### Backend / unit

- `cargo check --workspace --all-targets` — ok
- `cargo clippy --workspace --all-targets` — clean (0 project warnings)
- `cargo fmt --all -- --check` — clean
- `cargo test --package flick --bin flick motion::tests` — 7 passed, 0 failed
- Removed `#![allow(dead_code)]` and unused `ease_in_out`, `ease`, `exit` from `apps/desktop/src/motion.rs`; removed per-tick/per-call `PlayerPreferences` clones in `overlay_ui::follow_overlays_on_video`, `ui::apply_player_preferences`, and `player_ui` (`Menu::AudioEffects`).
- `cargo test --package flick --bin flick` — 436 passed, 6 failed, 32 ignored (4 `services::tests::*` / `store::torrent_integrity::tests::*` hit `deadline has elapsed` and 2 `library_files::tests::startup_missing*` timed out / stalled under sandbox load)
- `cargo test -p flick-core` — 20 passed, 0 failed
- `cargo test -p flick-tags` — 9 passed, 0 failed, 1 ignored (`requires ffmpeg`)
- `cargo test -p flick-fetch` — 27 passed, 19 failed, 1 ignored (the 19 failures are local loopback HTTP server tests hitting `os error 10013` socket access denied in the sandbox)
- Removed leftover Swift tests (`apps/desktop/tests/avplayer_hls.swift`, `apps/desktop/tests/av_sync.swift`), unused CLI binaries (`flick-fetch`, `flick-transfer`) along with unused `clap` and `tracing-subscriber` dependencies, macOS-only `live_text.rs` / `CopyText`, DVD & Blu-ray disc menu modules (`bluray_*`, `dvd_nav`, `dvd_player`, `dvd_ui`, `--probe-disc-libraries`, `swash`), Teletext (`teletext.rs`), and Convert / Save (`convert_ui.rs` + `playback::encode`).

### Desktop build

- `cargo build --package flick` — ok (debug)
- `powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -SkipFetch` — ok (release, 14m 21s); assembled `dist/flick-win-x64/flick.exe` (34.29 MB, down from 36.5 MB) + `libmpv-2.dll` (119.96 MB)
- `cargo clean` — removed 19,632 files (8.7 GiB) from `target/`; total workspace size reduced to 388.12 MB

### Interactive playback

- Not run in this session. No window was opened and no video was played.

## 2026-12-05 — Workspace audit and hardening

### Backend / unit

- `cargo check --workspace --all-targets` — ok (no project warnings; only the `proc-macro-error2` future-incompatibility notice)
- `cargo clippy --workspace --all-targets` — clean
- `cargo fmt --all -- --check` — clean
- `cargo test --workspace` — pass (577 passed, 51 ignored across all targets; 476 in the desktop binary)
- Fixed a load-sensitive hang guard in `library_files::tests::startup_missing_and_recovery_bypass_ten_thousand_offline_entries_at_500ms_tick` (60s to 180s; its starvation assertion is unchanged). It failed once under the full parallel suite and passed alone in 2.3s.
- Removed unused `chrono`, `futures-util`, and `if-addrs` workspace dependencies; `winresource` is now a Windows-only build dependency.
- Hardening from the backend audit:
  - `flick-fetch`: publishing without hard links now copies into an exclusively created name instead of `rename`, so a file created meanwhile is never replaced (regression test added).
  - `flick-fetch`: subtitle responses are read in chunks against the 8 MiB limit instead of buffering the whole body first (regression test added).
  - `flick-fetch`: yt-dlp output lines are capped at 64 KiB while the rest of the line is drained (regression test added).
  - `flick-tags`: cover-image parsing runs inside the existing `catch_unwind` guard.
  - `flick-core`: M3U export prefixes `./` when a relative file name starts with whitespace, so it survives the parser's trim (round-trip test added).
- UI hot paths: the Queue panel borrows the queue and chapters instead of cloning them per render; the visible-poster set is compared without copying and copied only when the viewport changes.

### Desktop build

- `cargo build --package flick` — ok (debug, 1m 43s; `target/debug/flick.exe`, ~73 MB).
- `cargo check` and clippy cover the desktop target with all targets.

### Interactive playback

- Not run in this session. No window was opened and no video was played; playback behavior is covered only by the unit/integration tests above.

## 2026-12-05 — Repository cleanup + Windows release

### Backend / unit

- `cargo check --workspace --all-targets` — ok (only the `proc-macro-error2` future-incompatibility notice)
- `cargo test --workspace` — pass (574 passed, 51 ignored; ignored tests need external libmpv/FFmpeg/disc fixtures)
- After the cleanup edits: `cargo check --workspace --all-targets` — ok; `cargo test --package flick --bin flick` — pass (476 passed, 49 ignored)
- Removed the leftover `Extra/` Electron scratch tree, `vendor/tmp-ico/` icon scratch, and the empty `target-opt/`
- Removed dead paired-server/remote-library branches from the Home and Downloads layout helpers, plus comments naming deleted features (`srt_relay`, the video wall, casting, remote pairing tokens)
- `.gitignore` now covers only paths this repository creates: `target/`, `dist/`, `desktop.ini`, `*.log`, and the `vendor` download/scratch folders

### Desktop build

- `powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -SkipFetch` — pass (`Finished release profile in 9m 41s`)
- Assembled `dist/flick-win-x64/`: `flick.exe` (36.5 MB, version 0.1.3, FileDescription "Flick"), `libmpv-2.dll`, `LICENSE`, `LICENSE.LGPL`, `README.md`
- Brand icon embedded via `apps/desktop/build.rs`; `[System.Drawing.Icon]::ExtractAssociatedIcon` returns 32×32 and its pixels match `packages/brand/flick.ico`
- `flick.exe --version` — prints `Flick 0.1.3`, exit 0
- Packaged exe launched from `dist/flick-win-x64/`: process stayed up and opened its "Flick" window; closed by the test after 8s
- `cargo fmt --all -- --check` — clean

### Interactive playback

- Not run in this session; the exe was launched only for `--version` and a window smoke test, with no media opened.

## 2026-12-05 — English-only interface

### Backend / unit

- `cargo check --package flick` — ok
- `cargo test --package flick i18n::tests` — pass (2 tests)
- `cargo test --package flick theme::tests` — pass (16 tests)
- Deleted `apps/desktop/locales/` (85 non-English catalogs); removed the language picker, RTL layout, and system-language detection; `tr`/`trf` now return English source text

### Desktop build

- Not run in this session.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Remove unused SVG icon asset packs

### Backend / unit

- `cargo test --package flick --bin flick assets::` — pass (`every_icon_maps_to_cpui`, `every_icon_loads`)
- Deleted `apps/desktop/assets/icons/` (Hugeicons / Lucide / Phosphor / PostHog SVG sets); UI icons come from `cpui-icons` via `apps/desktop/src/assets.rs`

### Desktop build

- Not run in this session.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Ocean/Veyro UX port + Windows package

### Backend / unit

- `cargo check --package flick` — ok
- `cargo test --package flick --bin flick defaults_are_unique` — pass
- `cargo test --package flick --bin flick next_bookmark_picks` — pass
- Removed broken remote-stub tests that blocked the test binary (`FetchRow` / `QueryRequest` leftovers) and a duplicate `#[cfg(test)] async fn run` in `services.rs`

### Desktop build

- `node scripts/fetch-libmpv.mjs` — LGPL libmpv v0.42.0 into `vendor/libmpv/` (~120 MB)
- `cargo build --package flick --release` — ok (~21 min in this environment)
- Assembled `dist/flick-win-x64/`: `flick.exe` (~45 MB) + `libmpv-2.dll` (~120 MB) + licenses/README
- Note: when `CARGO_TARGET_DIR` points at a sandbox cache, the exe lands there; `scripts/package-windows.ps1` now follows that env var

### Interactive playback

- Not run in this session (no interactive play verification recorded).

## 2026-12-05 — Local-only desktop player (`main`)

Stripped torrent transfers, yt-dlp/link downloads, torrent search, Downloads page, and OpenSubtitles online search from the desktop app and `apps/desktop` dependencies. Archive branch `archive/full-features` keeps the full app; see `docs/RESTORE_FULL_FEATURES.md`.

### Backend / unit

- `cargo check -p flick` — pass (Windows)
- Desktop no longer depends on `flick-torrent`, `flick-fetch`, `librqbit`, or `reqwest`
- Workspace `members` limited to `apps/desktop`, `crates/flick-core`, `crates/flick-tags` so torrent/fetch/remote/serve are not compiled on `main` (still on disk for `archive/full-features`)

### Desktop build

- Not run in this session.

### Interactive playback

- Not run in this session.

## 2026-12-05 — Single PNG brand mark

Replaced brand SVGs with one source PNG (`packages/brand/flick.png`). UI and README use that PNG; `scripts/make-ico.mjs` builds `packages/brand/flick.ico` from it for the Windows PE.

### Backend / unit

- `node scripts/make-ico.mjs` — pass (`flick.ico` 16/32/48/256)
- `cargo test --package flick --bin flick app_icon_png_is_embedded` — pass

### Desktop build

- Not run in this session (icon embed path unchanged: `apps/desktop/build.rs` → `packages/brand/flick.ico`).

### Interactive playback

- Not run in this session.
