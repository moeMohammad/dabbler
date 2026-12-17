# Third-Party Licenses & Notices

- **Last Updated**: 2026-12-17
- **Scope**: Bundled sidecar binaries, Rust core/FFI crates, and native platform UI dependencies

Dabbler is licensed under the MIT License. Binary distributions bundle standalone third-party tools and link open-source (and, on Windows, proprietary-but-redistributable Microsoft) libraries governed by their respective licenses below. The MIT License covers Dabbler's own code only.

**Where the license files are in each Windows package**: the installer (`Dabbler-<version>-x64.exe`, which also shows `apps/windows/installer/EULA.txt` as a click-through license page) and the portable ZIP (`Dabbler-<version>-x64.zip`) contain the same publish folder, with a `licenses\` directory next to `Dabbler.exe`:

| File in `licenses\` | Covers |
|---|---|
| `LICENSE.txt` | Dabbler (MIT) |
| `THIRD_PARTY_LICENSES.md` | This file |
| `Microsoft-WindowsAppSDK-LICENSE.txt`, `Microsoft-WindowsAppSDK-NOTICE.txt` | Microsoft Windows App SDK runtime (Microsoft Software License Terms) and its third-party notices |
| `Microsoft-WebView2-LICENSE.txt`, `Microsoft-WebView2-NOTICE.txt` | Microsoft WebView2 SDK interop DLLs (BSD-3-Clause) |
| `dotnet-LICENSE.txt`, `dotnet-ThirdPartyNotices.txt` | Self-contained .NET runtime (MIT); best-effort copy from the build machine's dotnet root, present only if found there |
| `FFmpeg-COPYING-LGPLv3.txt`, `FFmpeg-COPYING-GPLv3.txt` | FFmpeg/FFprobe (LGPL-3.0-or-later, which incorporates GPL-3.0) |

These are copied by `Content` items in `apps/windows/src/UniversalDownloader/UniversalDownloader.csproj`; the FFmpeg texts are FFmpeg's own `COPYING.LGPLv3`/`COPYING.GPLv3`, committed under `apps/windows/licenses/`.

---

## 1. Bundled Sidecar Binaries

Dabbler invokes sidecar binaries strictly as **separate standalone subprocesses** (via direct `argv` execution, never linked into our binary).

### yt-dlp (and bundled yt-dlp-ejs)
- **Project**: <https://github.com/yt-dlp/yt-dlp>
- **License**: The Unlicense (Public Domain dedication)
- **Role**: Media metadata extraction, format selection, playlist handling, browser cookie extraction, and downloading.
- **Bundled components**: The official standalone executables (including Windows `yt-dlp.exe`) are PyInstaller bundles that also contain CPython (PSF-2.0), OpenSSL, SQLite, libffi, bzip2, Microsoft Visual C++ runtime distributable code and other components under their own licenses. yt-dlp aggregates those notices in <https://github.com/yt-dlp/yt-dlp/blob/master/THIRD_PARTY_LICENSES.txt> (not published as a release asset, so Dabbler links to it rather than bundling it). `scripts/fetch-sidecars.py` fetches the `latest` release by default, and the app can self-update `yt-dlp`.

### FFmpeg & FFprobe
- **Project**: <https://ffmpeg.org>
- **Role**: Stream muxing (`bestvideo + bestaudio` -> MP4) and MP3 audio extraction (`192 kbps`).
- **Windows & Linux Builds**:
  - **Source**: [BtbN/FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds) (`lgpl` static build variant by default in `scripts/fetch-sidecars.py --ffmpeg-license lgpl`).
  - **License**: **GNU Lesser General Public License v3.0 or later (LGPL-3.0-or-later)**. BtbN's `lgpl` variant is configured with `--enable-version3` (`variants/defaults-lgpl.sh`, shipping `COPYING.LGPLv3` as the archive's `LICENSE.txt`), so it is LGPL v3, not v2.1. With `--ffmpeg-license gpl` the build is GPL-3.0-or-later.
  - **Known gap (exact corresponding source)**: `scripts/fetch-sidecars.py` downloads the moving `ffmpeg-master-latest-*` asset from the `latest` release tag, so the shipped binary's exact source revision is not pinned or recorded by Dabbler (it is visible only in the `ffmpeg -version` string, e.g. `N-<n>-g<commit>`). Recommended: pin a dated BtbN autobuild tag (e.g. `autobuild-YYYY-MM-DD-HH-MM`) with its SHA-256, and attach or mirror the matching FFmpeg source and BtbN build scripts with each Dabbler release, because BtbN prunes old autobuilds.
- **macOS Builds**:
  - **Source**: [eugeneware/ffmpeg-static](https://github.com/eugeneware/ffmpeg-static) release `b6.1.1` (`ffmpeg-darwin-arm64`, `ffprobe-darwin-arm64`, `ffmpeg-darwin-x64`, `ffprobe-darwin-x64`).
  - **License**: **GNU General Public License (GPL) v3.0** (matching upstream `darwin-*.LICENSE` distributed with `ffmpeg-static`).
- **Source Code & Compliance Notice**:
  - Complete corresponding source code, configure flags, and build scripts for FFmpeg builds are publicly available from <https://ffmpeg.org/download.html>, <https://github.com/BtbN/FFmpeg-Builds>, and <https://github.com/eugeneware/ffmpeg-static> (release `b6.1.1`).
  - Because `ffmpeg` and `ffprobe` are executed strictly as independent external executables over OS process boundaries, Dabbler's own source code remains MIT-licensed while shipped FFmpeg executables remain governed by their respective LGPL/GPL licenses.

### Deno
- **Project**: <https://github.com/denoland/deno>
- **License**: MIT License
- **Role**: Standalone JavaScript runtime invoked by `yt-dlp` for YouTube EJS signature/challenge solving.

---

## 2. Rust Core & UniFFI Dependencies (`crates/downloader-core`, `crates/downloader-ffi`)

| Crate | License | Source |
|---|---|---|
| `uniffi` (`=0.32.2`) | MPL-2.0 | <https://github.com/mozilla/uniffi-rs> |
| `uniffi-bindgen-cs` (`v0.12.1+v0.32.2`, build-time codegen) | MPL-2.0 | <https://github.com/NordSecurity/uniffi-bindgen-cs> |
| `tokio` | MIT | <https://github.com/tokio-rs/tokio> |
| `reqwest` / `hyper` / `rustls` | MIT OR Apache-2.0 / ISC | <https://github.com/seanmonstar/reqwest> |
| `rusqlite` (bundled SQLite) | MIT (SQLite: Public Domain) | <https://github.com/rusqlite/rusqlite> |
| `serde` / `serde_json` | MIT OR Apache-2.0 | <https://github.com/serde-rs/serde> |
| `directories` | MIT OR Apache-2.0 | <https://github.com/dirs-dev/directories-rs> |
| `thiserror` | MIT OR Apache-2.0 | <https://github.com/dtolnay/thiserror> |
| `uuid` | Apache-2.0 OR MIT | <https://github.com/uuid-rs/uuid> |
| `regex` | MIT OR Apache-2.0 | <https://github.com/rust-lang/regex> |
| `sha2` / `hex` | MIT OR Apache-2.0 | <https://github.com/RustCrypto/hashes> |
| `tracing` | MIT | <https://github.com/tokio-rs/tracing> |
| `url` | MIT OR Apache-2.0 | <https://github.com/servo/rust-url> |
| `libc` | MIT OR Apache-2.0 | <https://github.com/rust-lang/libc> |
| `windows-sys` | MIT OR Apache-2.0 | <https://github.com/microsoft/windows-rs> |

---

## 3. Native Platform UI & Packaging Dependencies

### macOS (`apps/macos`)
- Apple SwiftUI, AppKit, Foundation, UserNotifications (system OS frameworks).
- XcodeGen (build-time project generation, MIT License).

### Windows (`apps/windows`)
- **Microsoft Windows App SDK / WinUI 3** (`Microsoft.WindowsAppSDK` `1.7.260224002`): **proprietary** — "Microsoft Software License Terms – Microsoft Windows App SDK" (NuGet `license.txt`, `requireLicenseAcceptance=true`), **not** MIT. Because the app is published with `WindowsAppSDKSelfContained=true`, the binary runtime (`Microsoft.UI.Xaml.dll`, `Microsoft.WindowsAppRuntime*.dll`, etc.) is bundled unmodified in the app folder and redistributed as **Distributable Code under §3** of those terms: Dabbler must add significant primary functionality (§3(b)(i)), require distributors and end users to agree to terms protecting it and Microsoft at least as much (§3(b)(ii), met by the installer's EULA pass-through and the bundled license file), indemnify Microsoft (§3(b)(iii)), not use Microsoft trademarks to suggest endorsement (§3(c)(i)), not subject it to a copyleft license (§3(c)(ii)), and keep Microsoft notices intact (§4(c)). Shipped as `licenses\Microsoft-WindowsAppSDK-LICENSE.txt` + `-NOTICE.txt`. Source/info: <https://github.com/microsoft/WindowsAppSDK>.
- **Microsoft WebView2 SDK** (`Microsoft.Web.WebView2` `1.0.2903.40`, a dependency of the Windows App SDK; referenced directly only to locate its license files): BSD-3-Clause (NuGet `LICENSE.txt`) plus `NOTICE.txt`. Its WinAppSDK targets copy `Microsoft.Web.WebView2.Core.Projection.dll` and `Microsoft.Web.WebView2.Core.dll` into the output. Dabbler does not use a WebView; the Edge WebView2 Runtime itself is not bundled.
- **.NET runtime** (self-contained `Microsoft.NETCore.App` runtime pack): MIT, with third-party notices. Best-effort copy of the dotnet root `LICENSE.txt`/`ThirdPartyNotices.txt` into `licenses\`.
- **C#/WinRT** (`WinRT.Runtime.dll`): MIT (<https://github.com/microsoft/CsWinRT>). **Windows SDK projection** (`Microsoft.Windows.SDK.NET.dll`, from the `Microsoft.Windows.SDK.NET.Ref` targeting pack chosen by the .NET SDK): Microsoft Windows SDK license (<https://aka.ms/WinSDKLicenseURL>); this is standard for every C# WinRT app, but its license file is not currently copied into `licenses\`.
- **CommunityToolkit.Mvvm** (`8.4.0`): MIT License (<https://github.com/CommunityToolkit/dotnet>).
- **Inno Setup** (build-time installer packaging): Inno Setup License (<https://jrsoftware.org/files/is/license.txt>).
- **xUnit** (test-only): Apache-2.0 License.

### Linux (`apps/linux`)
- **`gtk4-rs` (`gtk4`, `gio`, `glib`, `gdk4`, `pango`, `cairo-rs`)**: MIT License (<https://github.com/gtk-rs/gtk4-rs>).
- **`libadwaita-rs`**: MIT License (<https://gitlab.gnome.org/World/Rust/libadwaita-rs>).
- **GTK 4 & Libadwaita** (system/Flatpak runtime libraries): LGPL-2.1-or-later.
- **`async-channel`**: Apache-2.0 OR MIT.
- **`blueprint-compiler`** (build-time UI template compiler): LGPL-3.0-or-later.
- **`appimagetool`** (build-time packaging): MIT License.
