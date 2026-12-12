# 0001: Truly Native Per-OS UIs with Shared Rust Core & Managed Sidecars

- **Status**: Accepted
- **Date**: 2026-12-12
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md), [SIDECAR_BINARIES.md](../specs/SIDECAR_BINARIES.md), [MACOS.md](../platforms/MACOS.md), [WINDOWS.md](../platforms/WINDOWS.md), [LINUX.md](../platforms/LINUX.md)

## Context

The initial prototype in `/Users/mohammad/coding/tools` combined a local Python FastAPI server (`backend.py` + `universal_downloader/`) with a standalone browser UI (`index.html`, `styles.css`, `app.js`). While clean and testable, it required users to maintain a Python environment, manually launch a terminal backend on `127.0.0.1:8000`, open an HTML file in a browser, and manage `ffmpeg` / JS runtimes manually.

To turn this into a first-class desktop utility on **macOS**, **Windows**, and **Linux**, we needed an architecture that:
1. Feels genuinely native on every OS (native typography, window chrome, file dialogs, dark mode, Dock/Taskbar/Portal integration, low RAM footprint, instant startup).
2. Avoids duplicating complex download, cookie discovery, collision-free playlist naming, and sidecar update logic three times.
3. Requires zero Python installation from end users while staying resilient to rapid YouTube and Instagram extractor changes.

## Decision

1. **Shared Rust Core (`crates/downloader-core`)**:
   - Implement all domain logic, validation, queue management, `yt-dlp` subprocess orchestration, collision-free staging/renaming, cross-platform browser cookie resolution, settings/history persistence, and sidecar management in Rust.
2. **Truly Native UI per Platform**:
   - **macOS (`apps/macos`)**: SwiftUI + minimal AppKit bridges, consuming `downloader-core` via UniFFI (`DownloaderCoreFFI.xcframework` + generated Swift package).
   - **Windows (`apps/windows`)**: WinUI 3 (Windows App SDK, unpackaged self-contained .NET 8/9 C#), consuming `downloader-core` via `uniffi-bindgen-cs` (`downloader_ffi.dll` + generated C# bindings).
   - **Linux (`apps/linux`)**: GTK4 + Libadwaita + Blueprint (`.blp`) written in Rust (`gtk4-rs` / `libadwaita-rs`), linking `downloader-core` directly inside the Cargo workspace.
3. **Managed Standalone Sidecar Binaries**:
   - Ship and manage official standalone `yt-dlp`, `ffmpeg`/`ffprobe`, and `deno` (JS runtime for YouTube EJS challenges) binaries. Allow atomic, checksum-verified in-app updates of `yt-dlp` without shipping a full app release every time YouTube changes its player JS.
4. **Focused v1 Target Scope**:
   - Support **YouTube** (MP4 video at 1080p/720p/480p and MP3 audio at 192 kbps) and **Instagram** (Reels, Posts, Carousels, authenticated media), dropping Vimeo from v1 while keeping the internal target model cleanly extensible.

## Alternatives Considered

1. **Tauri v2 (Webview + Rust backend)**:
   - *Pros*: Single frontend codebase; could directly reuse `index.html`/`styles.css`/`app.js`.
   - *Cons*: Still feels web-rendered rather than OS-native (no genuine SwiftUI/WinUI/Libadwaita controls, native HIG spacing, or system materials/menus); webview behavioral differences across WebKitGTK, WebView2, and WKWebView.
2. **Bundled Python Core (`universal_downloader` via PyInstaller/Nuitka sidecar)**:
   - *Pros*: Direct reuse of existing Python code and subclassing `YoutubeDL.prepare_filename`.
   - *Cons*: Slower cold start, larger binary overhead, harder cross-OS packaging and code signing, and still requires shipping `ffmpeg` + `deno` alongside `yt-dlp`. Staging-dir + `after_move` commit in Rust achieves the exact same collision-free playlist naming cleanly with official `yt-dlp` standalone binaries.
3. **Cross-Platform GUI Framework (Avalonia, Qt6, Slint, Flutter)**:
   - *Pros*: Single UI codebase.
   - *Cons*: Compromises platform fidelity (custom-drawn widgets instead of native SwiftUI, WinUI 3, and GTK4/Libadwaita).

## Consequences

- **Positive**:
  - First-class native look, feel, accessibility, and startup speed on macOS, Windows, and Linux.
  - Core behavior (format selection, cookie discovery, collision-free playlist renaming, error hints) is written and tested once in Rust.
  - Users install a single native app with zero Python or manual CLI setup.
- **Trade-offs**:
  - Three separate UI projects must be maintained and kept visually/functionally aligned via [UI_UX_SPEC.md](../specs/UI_UX_SPEC.md).
  - UniFFI (`uniffi-rs`) and `uniffi-bindgen-cs` versions must remain strictly pinned together (documented in [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md)).
  - Platform-specific distribution policies must avoid restrictive sandboxes that block spawning updated `yt-dlp` binaries or reading browser cookie databases (non-sandboxed Developer ID notarized macOS app; unpackaged self-contained WinUI 3 app on Windows; carefully scoped permissions on Linux).
