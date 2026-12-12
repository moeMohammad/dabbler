# Third-Party Licenses & Notices

- **Last Updated**: 2026-12-12
- **Scope**: Bundled sidecar binaries, Rust core/FFI crates, and native platform UI dependencies

Universal Downloader is licensed under the MIT License. Binary distributions bundle standalone third-party tools and link open-source libraries governed by their respective licenses below.

---

## 1. Bundled Sidecar Binaries

Universal Downloader invokes sidecar binaries strictly as **separate standalone subprocesses** (via direct `argv` execution, never linked into our binary).

### yt-dlp (and bundled yt-dlp-ejs)
- **Project**: <https://github.com/yt-dlp/yt-dlp>
- **License**: The Unlicense (Public Domain dedication)
- **Role**: Media metadata extraction, format selection, playlist handling, browser cookie extraction, and downloading.

### FFmpeg & FFprobe
- **Project**: <https://ffmpeg.org>
- **Role**: Stream muxing (`bestvideo + bestaudio` -> MP4) and MP3 audio extraction (`192 kbps`).
- **Windows & Linux Builds**:
  - **Source**: [BtbN/FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds) (`lgpl` static build variant by default in `scripts/fetch-sidecars.py --ffmpeg-license lgpl`).
  - **License**: **GNU Lesser General Public License (LGPL) v2.1 or later** (or GPL v3 if `--ffmpeg-license gpl` is explicitly chosen).
- **macOS Builds**:
  - **Source**: [eugeneware/ffmpeg-static](https://github.com/eugeneware/ffmpeg-static) release `b6.1.1` (`ffmpeg-darwin-arm64`, `ffprobe-darwin-arm64`, `ffmpeg-darwin-x64`, `ffprobe-darwin-x64`).
  - **License**: **GNU General Public License (GPL) v3.0** (matching upstream `darwin-*.LICENSE` distributed with `ffmpeg-static`).
- **Source Code & Compliance Notice**:
  - Complete corresponding source code, configure flags, and build scripts for FFmpeg builds are publicly available from <https://ffmpeg.org/download.html>, <https://github.com/BtbN/FFmpeg-Builds>, and <https://github.com/eugeneware/ffmpeg-static> (release `b6.1.1`).
  - Because `ffmpeg` and `ffprobe` are executed strictly as independent external executables over OS process boundaries, Universal Downloader's own source code remains MIT-licensed while shipped FFmpeg executables remain governed by their respective LGPL/GPL licenses.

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
- **Microsoft Windows App SDK / WinUI 3**: MIT / Microsoft Software License (<https://github.com/microsoft/WindowsAppSDK>).
- **CommunityToolkit.Mvvm**: MIT License (<https://github.com/CommunityToolkit/dotnet>).
- **Inno Setup** (build-time installer packaging): Inno Setup License (<https://jrsoftware.org/files/is/license.txt>).
- **xUnit** (test-only): Apache-2.0 License.

### Linux (`apps/linux`)
- **`gtk4-rs` (`gtk4`, `gio`, `glib`, `gdk4`, `pango`, `cairo-rs`)**: MIT License (<https://github.com/gtk-rs/gtk4-rs>).
- **`libadwaita-rs`**: MIT License (<https://gitlab.gnome.org/World/Rust/libadwaita-rs>).
- **GTK 4 & Libadwaita** (system/Flatpak runtime libraries): LGPL-2.1-or-later.
- **`async-channel`**: Apache-2.0 OR MIT.
- **`blueprint-compiler`** (build-time UI template compiler): LGPL-3.0-or-later.
- **`appimagetool`** (build-time packaging): MIT License.
