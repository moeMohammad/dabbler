# App Self-Updates

- **Status**: Active
- **Last Updated**: 2026-12-17
- **Scope**: `crates/downloader-core/src/app_update/`, the `DownloaderService` / `DownloaderClient` update API, the update banner and settings controls in all three apps, and the Inno Setup self-update hook
- **Related Docs**: [RELEASES_AND_VERSIONING.md](RELEASES_AND_VERSIONING.md), [FFI_CONTRACT.md](FFI_CONTRACT.md), [SETTINGS_AND_STORAGE.md](SETTINGS_AND_STORAGE.md), [UI_UX_SPEC.md](UI_UX_SPEC.md), [MACOS.md](../platforms/MACOS.md), [WINDOWS.md](../platforms/WINDOWS.md), [LINUX.md](../platforms/LINUX.md)

Dabbler checks GitHub Releases for a newer stable version. When one exists it tells the user, and in one click it downloads, verifies and installs the update, then restarts. The user never has to download a binary by hand. This updates the **app itself**. The `yt-dlp` sidecar's self-update is separate (see [SIDECAR_BINARIES.md](SIDECAR_BINARIES.md)).

---

## 1. Update Feed

- **Endpoint**: `https://api.github.com/repos/moeMohammad/dabbler/releases/latest` (`APP_RELEASES_API_URL`). GitHub's `/releases/latest` never returns drafts or pre-releases, so `vX.Y.Z-rc.N` tags are **never** offered. The core also rejects any tag that isn't plain `X.Y.Z`.
- **Comparison**: the tag (`vX.Y.Z`) is compared numerically with `CURRENT_APP_VERSION` (the workspace version, kept in sync with every app by `scripts/bump-version.py`). The update is offered only when it is strictly newer.
- **Assets** come from the naming in [RELEASES_AND_VERSIONING.md §7](RELEASES_AND_VERSIONING.md):

| Platform | Asset downloaded | Install strategy |
| :--- | :--- | :--- |
| macOS arm64 | `Dabbler-X.Y.Z-arm64.dmg` | Mount the DMG with `hdiutil` (`-nobrowse -readonly`). `ditto` `Dabbler.app` to a hidden folder beside the running bundle. Rename the old bundle aside, rename the new one into place, delete the old one, detach the DMG. |
| Windows x64 (and arm64 via emulation) | `Dabbler-X.Y.Z-x64.exe` | Spawn the Inno Setup installer detached with `/SILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /update=1`. It upgrades in place (same `AppId` and folder; Setup always runs per user, so an older all-users install in a custom folder is not upgraded and gets a separate per-user copy) and then relaunches Dabbler (the `IsSelfUpdate` `[Run]` entry in `UniversalDownloader.iss`). |
| Linux x86_64 | `Dabbler-X.Y.Z-x86_64.AppImage` | Copy it beside `$APPIMAGE`, `chmod 755`, then `rename` it over `$APPIMAGE`. The running AppImage keeps its old inode mounted. |

- **Integrity**: the release's `SHA256SUMS` asset is fetched, and the downloaded file must match its entry and the advertised byte length. A mismatch deletes the file and reports `Failed`. HTTPS from GitHub plus the checksum gives the same trust as a manual download from the Releases page. The binaries are not code-signed (see [WINDOWS.md](../platforms/WINDOWS.md), [MACOS.md](../platforms/MACOS.md)).
- **Network**: the API call uses a 20 s total timeout. The asset download uses a 20 s connect timeout and a 60 s read (stall) timeout, with no total limit, because assets are 120–250 MB. The client is the same `reqwest` client as the sidecar updater (Dabbler User-Agent plus custom CA bundle env vars).
- **Downloads** are staged in `<cache_dir>/updates/` (see [SETTINGS_AND_STORAGE.md](SETTINGS_AND_STORAGE.md)) as `<asset>.partial` and renamed once verified. The folder is wiped at the next app start.

## 2. Install Target Detection

`app_update::install::detect_install_target()` decides whether **this** copy can replace itself. It sets `AppUpdateInfo.can_auto_install`:

| Platform | Auto-install when | Otherwise (notify-only) |
| :--- | :--- | :--- |
| macOS | The executable lives in a `*.app` whose parent folder is writable and is not an App Translocation path | The app is run from the DMG, Downloads (translocated) or a read-only folder |
| Windows | `unins000.exe` sits beside `Dabbler.exe` (an Inno Setup install) | Portable ZIP |
| Linux | `$APPIMAGE` is set, is a file, and its folder is writable, and the executable is inside `$APPDIR` (both variables can be inherited from another app's AppImage) | Source, `cargo install` or other package-managed builds |

Notify-only builds still get the banner, but the primary button opens `release_url` in the browser instead of downloading.

## 3. State Machine

`AppUpdateState` is pushed with `DownloaderEvent::AppUpdateStateChanged { state }` and can be read at any time with `get_app_update_state()`:

```
Idle ──check──▶ Checking* ──▶ UpToDate { current_version }
                         ├──▶ Available { info }
                         └──▶ Failed { message, info: None }*
Available ──download_app_update()──▶ Downloading { info, downloaded_bytes, total_bytes } (≈5 Hz)
Downloading ──verified──▶ ReadyToInstall { info }
            └─error────▶ Failed { message, info: Some } ──download_app_update()──▶ Downloading (retry)
ReadyToInstall ──install_app_update()──▶ Installing { info } ──▶ (UI quits)
                                      └─error──▶ Failed { message, info: Some }
Available/Failed ──skip_app_update_version(v)──▶ Idle
```

`*` = only for **user-initiated** checks. Automatic checks:
- never emit `Checking`;
- keep the previous state on network or API errors (they are silent, so offline or rate-limited users aren't nagged);
- map an update whose version equals `settings.skipped_app_version` to `Idle`.

A user-initiated check ignores the skipped version. One started while an automatic check is running takes that check over: it shows `Checking` at once and the result counts as user-initiated. Checks never interrupt `Downloading`, `ReadyToInstall` or `Installing`.

## 4. API (core `DownloaderService` = FFI `DownloaderClient`)

| Method | Notes |
| :--- | :--- |
| `current_app_version() -> String` | `CURRENT_APP_VERSION` |
| `get_app_update_state() -> AppUpdateState` | Snapshot |
| `start_automatic_app_update_checks()` | Idempotent. Call once after the main window is shown. Wipes stale downloads. First check after 8 s, then every 12 h, re-reading `auto_check_app_updates` each time. Also starts the automatic `yt-dlp` updates ([SIDECAR_BINARIES.md §5](SIDECAR_BINARIES.md)). |
| `check_for_app_update(user_initiated: bool)` | Non-blocking |
| `download_app_update() -> Result<()>` | Allowed from `Available` or `Failed { info: Some }` with `can_auto_install`. Otherwise returns `UpdateBlocked`. Non-blocking. |
| `install_app_update() -> Result<AppUpdateInstallResult>` | **Blocking** (macOS copies a ~300 MB bundle), so call it off the UI thread. If the downloaded file has disappeared, the state becomes `Failed { info: Some }`, so it can be downloaded again. Refused with `UpdateBlocked` while downloads are active or when nothing is `ReadyToInstall`. On success the UI **must quit**, launching `relaunch_path` first when it is `Some` (macOS bundle or AppImage). On Windows it is `None`, because the installer relaunches Dabbler. |
| `skip_app_update_version(version)` | Persists `skipped_app_version` (with any leading `v` stripped) and returns an offered update to `Idle` |

Errors: `CoreError::AppUpdateBlocked` maps to `FfiError::UpdateBlocked` and `CoreError::AppUpdateFailed` maps to `FfiError::Internal`.

Settings: `auto_check_app_updates: bool` (default `true`, in `AppSettingsDto`). `skipped_app_version: Option<String>` is core-managed and **not** in the DTO; `update_settings` preserves the stored value.

## 5. UX (all three apps)

**Update banner** at the top of the main window content, above the hero card. It is **one slim row (about 36 pt)**:
- a single-line message that truncates rather than wraps;
- one small matte primary button;
- secondary actions as plain text buttons;
- a small ✕.

A thin progress bar appears under the message only while downloading. Details that don't fit go in the message's tooltip. Copy is short and in sentence case:

| State | Message (tooltip) | Actions |
| :--- | :--- | :--- |
| `Available`, `can_auto_install` | "Dabbler {latest} is available" ("You have {current}") | **Update** (`download_app_update`) · Release notes (open `release_url`) · Skip · ✕ (hide until next launch) |
| `Available`, notify-only | Same | **Download** (open `release_url`) · Skip · ✕ |
| `Downloading` | "Downloading {latest}… {n}%" ("{x} MB of {y} MB"), plus a thin bar | none |
| `ReadyToInstall` | "Dabbler {latest} is ready" | **Restart to update** (`install_app_update`) · ✕ |
| `Installing` | "Installing update…" plus a spinner | none (controls disabled) |
| `Failed { info: Some }` | The core's message in full. It already says what failed, so the UIs add no prefix | **Retry** (`download_app_update`) · Download (open `release_url`) · ✕ |

Hidden for `Idle`, `Checking`, `UpToDate`, `Failed { info: None }`, and after ✕ for the same version in this session. If **Restart to update** returns `UpdateBlocked` (active downloads), the refusal message is shown inline in the banner.

**Settings** ("App Updates" group, next to the yt-dlp tools controls):
- Toggle **Check for Dabbler updates automatically** (bound to `auto_check_app_updates`).
- Line **Version {current}** plus a **Check for Updates** button (`check_for_app_update(true)`).
- A status line from the state: "Checking…", "Dabbler is up to date.", "Version {latest} is available.", the failure message, or download progress.

**macOS** also has **Check for Updates…** in the app menu, right after About. Its result shows in the banner. If a menu-initiated check ends `UpToDate` or `Failed`, a small alert reports it.

**Restart sequence after `install_app_update` succeeds:**
- **macOS**: `NSWorkspace.openApplication(at: relaunch_path)` with `createsNewApplicationInstance = true`, then `NSApp.terminate`.
- **Windows**: `shutdown()`, then `Application.Current.Exit()`.
- **Linux**: store `relaunch_path` and quit the GTK app. After `app.run()` returns, `main` spawns the AppImage. This waits until the old instance has released its D-Bus name, otherwise GApplication uniqueness would just re-activate the dying instance.

## 6. Testing

- **Debug-only feed override**: debug builds (`cfg(debug_assertions)`) read `DABBLER_UPDATE_FEED_URL` in place of the GitHub endpoint, for manual end-to-end tests against a local fake release (for example a `python3 -m http.server` serving a release JSON, an asset and `SHA256SUMS`). Release builds always use GitHub.

- `crates/downloader-core/src/app_update/tests.rs` covers:
  - version parsing (rejecting `-rc`) and asset names;
  - manual versus auto-install evaluation;
  - the atomic AppImage swap;
  - Linux target detection;
  - an **end-to-end check → download → SHA-256 verify → AppImage install** against a local HTTP server;
  - a checksum mismatch, which deletes the file and allows a retry;
  - silent background failures;
  - the skipped version, which is silent on automatic checks and shown on manual ones.
- `crates/downloader-ffi/tests/ffi_bridge_tests.rs` covers the API defaults, `UpdateBlocked` mapping, and `skipped_app_version` surviving `update_settings`.
- **Linux GTK end-to-end (2026-12-17)** with a debug build, a fake feed and a fake `$APPIMAGE`, driven through AT-SPI:
  - the automatic launch check showed the banner;
  - **Update** downloaded and verified the file and moved to **Restart to update**;
  - the app replaced `$APPIMAGE`, quit, and relaunched the new file with the old `APPDIR`/`APPIMAGE` variables cleared.
- Manual release check (after a new tag is live): install the previous release's macOS DMG, Windows `.exe` and Linux AppImage, launch each, and confirm the banner, download, restart and the new version in Settings.
