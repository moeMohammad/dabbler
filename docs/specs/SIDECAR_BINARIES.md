# Sidecar Binaries Specification

- **Status**: Active
- **Last Updated**: 2026-12-24
- **Scope**: `crates/downloader-core/src/sidecars/`, `scripts/fetch-sidecars.py`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [DOWNLOAD_ENGINE.md](DOWNLOAD_ENGINE.md), [MACOS.md](../platforms/MACOS.md), [WINDOWS.md](../platforms/WINDOWS.md), [LINUX.md](../platforms/LINUX.md)

---

## 1. Purpose

End users should install **Dabbler** and immediately download YouTube (1080p MP4 / MP3) and Instagram media with **zero Python, Homebrew, Chocolatey, or terminal setup**.

To achieve this, `downloader-core` manages three standalone native sidecar tools:

| Tool | Role | Update Cadence |
|---|---|---|
| **`yt-dlp`** | Media metadata extraction, stream selection, playlist iteration, browser cookie extraction, and downloading. Standalone official release binaries bundle `yt-dlp-ejs` challenge scripts. | **Frequent (weekly/on-demand)** — YouTube & Instagram break extractors regularly; app supports one-click/auto self-update of `yt-dlp` without full app reinstall. |
| **`ffmpeg` + `ffprobe`** | Merging separate `bestvideo + bestaudio` streams into MP4, extracting and encoding `192K` MP3 audio, and remuxing container metadata. | Bundled at build time. **Pinned** by release tag and SHA-256 in `scripts/fetch-sidecars.py`: macOS to `ffmpeg-static` `b6.1.1`, Windows/Linux to one dated `FFmpeg-Builds` autobuild (§3.1). |
| **`deno`** (`>= 2.3.0`) | Official recommended JavaScript runtime for `yt-dlp` External JavaScript (EJS) YouTube signature and `n`-parameter challenge solving. | **Pinned per app release** (updated with app releases). |

---

## 2. Binary Resolution Precedence

When `SidecarManager` resolves a binary (e.g., `yt-dlp`), it checks locations in strict deterministic order:

1. **Managed User Override (`<app_data_dir>/bin/<binary>`)** *(for `yt-dlp` self-updates or user-repaired tools)*:
   - Used if the file exists, is executable, and matches recorded integrity metadata (or passes `--version` probe).
   - If the **app-bundled** `yt-dlp` version is **newer** than the user-cached version (e.g., right after the user upgraded the main app), the newer bundled version takes precedence and clears the stale override.
2. **App-Bundled Sidecar (`<bundled_bin_dir>/<binary>`)**:
   - macOS: `Dabbler.app/Contents/Resources/bin/`
   - Windows: `<InstallDir>\bin\`
   - Linux: `$APPDIR/usr/bin/` (AppImage) or `<exe_dir>/bin/` (local installs)
3. **Optional System `PATH` Fallback** *(development mode)*:
   - Controlled by `Settings::allow_system_binaries` (default `false`, to avoid broken old system copies; Linux debug builds without bundled sidecars turn it on).

---

## 3. Platform Asset Matrix

`scripts/fetch-sidecars.py` downloads pinned, SHA-256-verified binaries during CI and local developer setup:

| Platform / Arch | `yt-dlp` Official Asset | `ffmpeg` / `ffprobe` Source | `deno` Official Asset |
|---|---|---|---|
| **macOS `arm64`** | `yt-dlp_macos` *(universal2)* | Static signed macOS `arm64` build (LGPL/GPL-compliant distribution) | `deno-aarch64-apple-darwin.zip` |
| **macOS `x86_64`** | `yt-dlp_macos` *(universal2)* | Static signed macOS `x86_64` build | `deno-x86_64-apple-darwin.zip` |
| **Windows `x86_64`** | `yt-dlp.exe` | FFmpeg-Builds `win64` static `ffmpeg.exe` + `ffprobe.exe` | `deno-x86_64-pc-windows-msvc.zip` |
| **Windows `arm64`** | `yt-dlp_arm64.exe` | FFmpeg-Builds `winarm64` static build | `deno-aarch64-pc-windows-msvc.zip` *(or x64 fallback)* |
| **Linux `x86_64`** | `yt-dlp_linux` | FFmpeg-Builds `linux64` static build | `deno-x86_64-unknown-linux-gnu.zip` |
| **Linux `aarch64`** | `yt-dlp_linux_aarch64` | FFmpeg-Builds `linuxarm64` static build | `deno-aarch64-unknown-linux-gnu.zip` |

> **Licensing Note**: Check FFmpeg build licensing (`LGPL` vs `GPL` if linking `libmp3lame` / `libx264`). Since `ffmpeg` is invoked strictly as a separate standalone process (not linked into our binary) and `libmp3lame` is LGPL, shipping LGPL static builds (or including the matching license notice + source offer for GPL builds) keeps distribution cleanly compliant. Document the chosen FFmpeg build license in `THIRD_PARTY_LICENSES.md` when packaging is implemented.

### 3.1 Moving the Windows/Linux FFmpeg pin

The builds come from [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds), called `BtbN/FFmpeg-Builds` until 2026-12-25. Their checksums are published in the same release, so a checksum fetched at build time cannot show that a release was replaced. The SHA-256 values are therefore kept in our repository, and the build fails if a file differs.

To move to a newer build:

1. Choose the **last autobuild of a month**. Upstream keeps those for two years and other dated builds for 14 days. The current one, `autobuild-2026-11-30-12-45`, is available until about November 2028.
2. Update `FFMPEG_AUTOBUILD_TAG`, `FFMPEG_AUTOBUILD_VERSION` and every entry of `FFMPEG_AUTOBUILD_SHA256` in `scripts/fetch-sidecars.py`. Compare that release's `checksums.sha256` with the digest and upload date GitHub shows for each file.
3. Update the version and commit in [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md) and `apps/windows/installer/EULA.txt`.

---

## 4. Startup Readiness Probe & Caching

On startup, `SidecarManager::new_with_cache()` avoids repeating slow cold PyInstaller `yt-dlp` unpacks on every launch:

1. **Fingerprint Probe Cache (`<cache_dir>/sidecar-probe-cache.json`)**:
   - Each successfully verified binary is cached by path and filesystem fingerprint (`file_size`, `mtime` secs/nanos, and Unix `inode`).
   - Unchanged executables resolve in **< 1 ms** without spawning a subprocess; any modified, replaced, or deleted file automatically invalidates its entry and triggers a live probe. Entries for paths that no longer exist, such as those of an earlier AppImage mount, are dropped at launch. `Failed` and `TimedOut` outcomes are never cached.
2. **Bundled Manifest Fast-Path (`<bundled_bin_dir>/sidecars-manifest.json`)**:
   - `scripts/fetch-sidecars.py` resolves concrete `yt-dlp` release tags and records `output_sizes`. When fetching for the machine it runs on, it also runs the other tools once to record their `resolved_version`. A later run that skips tools already present keeps their entries (and macOS packaging scripts stamp verified post-sign `resolved_version` + `output_sizes` before sealing the `.app` signature).
   - On the very first launch after a fresh install or app upgrade, bundled binaries whose executable bit and exact byte size match `sidecars-manifest.json` hydrate `SidecarStatus` synchronously to `Ready` in milliseconds instead of waiting ~10s for PyInstaller extraction.
3. **Concurrent Live Probes on Cache Miss (`SidecarManager::probe_all()`)**:
   - Uncached or changed tools are probed concurrently on Tokio (`yt-dlp` user + bundled candidates in parallel alongside `ffmpeg` and `deno`):
     - `yt-dlp --version` (timeout **`30s`** — PyInstaller standalone `yt-dlp_macos`, `yt-dlp.exe`, and `yt-dlp_linux` unpack ~40 MB on cold start and can exceed 10s under macOS Gatekeeper/XProtect or Windows Defender real-time scanning)
     - `ffmpeg -version` (first line only, timeout `10s`)
     - `deno --version` (first line only, timeout `10s`)
   - Probing distinguishes `ProbeOutcome::Ok(version)`, `ProbeOutcome::TimedOut`, and `ProbeOutcome::Failed`: a corrupt/unrunnable user-updated `yt-dlp` override (`Failed`) is automatically removed so bundled `yt-dlp` takes over, whereas a slow `TimedOut` probe **never** deletes a user override.
   - On macOS and Linux a probe retries for up to about 500 ms when the OS reports the executable as busy (`ETXTBSY`). A process forked while the file was being written can hold its write handle for a moment, so this is not a corrupt binary and must not remove a user override.
   - If spawning `yt-dlp` fails during a download, its cached probe entry is invalidated immediately so the next check re-probes live. Until the file runs again, its version isn't taken from the bundled manifest either.
   - One probe runs at a time. Refreshing while `yt-dlp` updates keeps the `Updating` status, because the update ends with its own probe. A probe removes a user override only if the file is still the one it probed.
   - A probe that times out ends the whole process tree, since the standalone `yt-dlp` is a launcher for another process.

It emits `DownloaderEvent::SidecarStatusChanged(SidecarStatus)` reporting:
- `state`: `Ready` | `Degraded` (e.g., `deno` missing — Instagram works, YouTube may fail) | `Missing` (missing `yt-dlp` or `ffmpeg`) | `Updating`
- Installed version string + resolved path for each tool (shown in **Settings > Tools**).

---

## 5. Safe Atomic Self-Update for `yt-dlp` (`sidecars/updater.rs`)

Because YouTube and Instagram frequently change site internals, Dabbler updates `yt-dlp` on its own once a day, and users can also start an update from Settings.

### TLS, Root Certificates & Proxy Support
`reqwest` is compiled with `rustls-tls-native-roots`, `rustls-tls-webpki-roots`, and `system-proxy` (zero OpenSSL dependency), AND `updater.rs` explicitly loads custom PEM bundles from `SSL_CERT_FILE`, `REQUESTS_CA_BUNDLE`, or `CURL_CA_BUNDLE` if set. This ensures HTTPS calls to GitHub Releases work reliably across macOS (Keychain + System Proxy), Windows (Schannel Root Store + WinHTTP Proxy), and Linux (`/etc/ssl/certs` + `SSL_CERT_FILE` + minimal containers via Mozilla webpki roots). Errors format the full nested `std::error::Error::source()` chain for clear diagnostics.

### Automatic Updates
`DownloaderService::start_automatic_app_update_checks()` also starts the `yt-dlp` loop, so UIs have nothing extra to call. It looks 8 s after launch and then every hour, and runs the algorithm below when all of these hold:
- `auto_check_yt_dlp_updates` is on (re-read each time);
- GitHub last answered a check, automatic or manual, at least 24 hours ago. The time is the mtime of `<app_data_dir>/bin/.last-update-check`. An offline attempt doesn't count, so it is retried within the hour. A failed download does count, so it is not retried hourly;
- no download is active and no other `yt-dlp` update is running;
- the current `yt-dlp` version is known.

It is silent: only an installed update emits `SidecarStatusChanged`, and failures are ignored (the button in Settings reports them). If a download starts before the swap, the update is dropped, `.last-update-check` is deleted, and the next hourly look tries again.

### Update Algorithm
1. **Guard**: Refuse update while any download job is actively running (`Preparing`, `Downloading`, `Processing`).
2. **Release Check**: Query GitHub Releases API (`https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest`) over TLS with an explicit `User-Agent` (`Dabbler/<version>`) and `20s` timeout. Compare `tag_name` (e.g., `2026.12.10`) with current active `yt-dlp --version`.
3. **Download & Checksum Verification**:
   - Download `SHA2-256SUMS` and the platform asset (`yt-dlp_macos`, `yt-dlp.exe`, `yt-dlp_linux`, etc.) into `<app_data_dir>/bin/.staging/<temp_name>`, clearing anything an interrupted update left there. The asset download has a 20 s connect timeout and a 60 s stall timeout but no total limit, so slow connections can finish.
   - Compute SHA-256 of the downloaded file in Rust (`sha2` crate) and verify exact match against `SHA2-256SUMS`. Abort & delete temp file immediately on mismatch.
4. **Executable Permissions & Smoke Test**:
   - Unix: set mode `0o755`.
   - macOS: ensure no quarantine xattr blocks execution; verify it launches cleanly via `<temp_path> --version` (`30s` timeout).
5. **Atomic Swap with Rollback**:
   - Check again that no download has started; if one has, delete the staged file and stop.
   - Move current `<app_data_dir>/bin/<yt-dlp>` (if present) to `<yt-dlp>.prev`.
   - Atomically rename `<temp_path>` -> `<app_data_dir>/bin/<yt-dlp>`.
   - Verify the swapped binary is executable (rolling back `<yt-dlp>.prev` if invalid), record the smoke-tested version into `sidecar-probe-cache.json` (avoiding redundant 10s PyInstaller re-unpacks), and re-run `probe_all()` to emit the updated `SidecarStatus`.
   - On Windows (where renaming over a locked `.exe` fails), wait for zero active jobs and verify handle release before swap.

---

## 6. Security & Code-Signing Considerations

- **macOS Notarization**: All bundled binaries inside `Contents/Resources/bin/` (`yt-dlp` signed with `YtDlpEntitlements.plist` granting `disable-library-validation` for PyInstaller's extracted Python framework, plus `ffmpeg`, `ffprobe`, `deno`) MUST be signed with Developer ID Application + hardened runtime (`codesign --options runtime`) before notarizing the `.app`/`.dmg`. User-updated `yt-dlp` stored in `~/Library/Application Support/Dabbler/bin/` runs outside the signed app bundle (which works because the app is non-sandboxed and verifies upstream SHA-256 checksums).
- **macOS Deno** — Re-sign Deno with `DenoEntitlements.plist` for the [JIT entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-jit). Without it V8 can fail with `Failed to reserve virtual memory for CodeRange` even when the version probe succeeds. The local installer records the signed size and verified version of all four executables, including `ffprobe`. The installer and macOS packaging workflow run `scripts/check-macos-deno.sh` against the bundled executable. It checks a JavaScript result from stdin in an isolated cache with network fetching disabled. Startup still uses the existing version and manifest probes.
- **Windows**: Ship sidecars in `<InstallDir>\bin\`, sign executables where certificates are available, and document SmartScreen behavior for unsigned dev builds.
- **Linux**: Avoid executing binaries from `noexec`-mounted `/tmp`; always place updated sidecars in `$XDG_DATA_HOME/dabbler/bin/`.
