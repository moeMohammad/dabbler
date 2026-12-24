# System Architecture

- **Status**: Active
- **Last Updated**: 2026-12-24
- **Scope**: Entire repository (`crates/downloader-core`, `crates/downloader-ffi`, `apps/macos`, `apps/windows`, `apps/linux`)
- **Related Docs**: [README.md](../README.md), [AGENTS.md](../AGENTS.md), [IMPLEMENTATION.md](../IMPLEMENTATION.md), [ADR-0001](decisions/0001-native-uis-and-rust-core.md), [ADR-0002](decisions/0002-pure-gtk4-de-adaptive-linux-ui.md), [ADR-0003](decisions/0003-core-owned-app-self-update.md)

---

## 1. Architectural Overview

**Dabbler** uses a **shared Rust core + thin native UI per OS** architecture:

- **Single Domain Core (`crates/downloader-core`)**: Owns 100% of business logic, validation, queue scheduling, `yt-dlp` / `ffmpeg` / `deno` subprocess orchestration, collision-free playlist staging, cross-platform browser cookie resolution, settings persistence, and download history.
- **UniFFI Bridge (`crates/downloader-ffi`)**: Exposes a coarse-grained, thread-safe, event-driven API to non-Rust UI layers (**Swift** on macOS via official UniFFI Swift bindings; **C#** on Windows via `uniffi-bindgen-cs`).
- **Direct Rust Linking on Linux (`apps/linux`)**: The Linux pure-GTK4 DE-adaptive app is written in Rust inside the same Cargo workspace and depends directly on `downloader-core`, avoiding FFI overhead while observing the exact same service boundaries.
- **Zero-Python Sidecar Runtime**: Downloads execute via managed standalone `yt-dlp`, `ffmpeg`/`ffprobe`, and `deno` binaries bundled with the app and safely self-updatable in the user's local app data directory.

```mermaid
flowchart TD
    subgraph UI["Truly Native Platform Frontends (Thin View + ViewModel Layers)"]
        MAC["macOS App (SwiftUI + AppKit)"]
        WIN["Windows App (WinUI 3 + C# .NET)"]
        LIN["Linux App (Pure GTK4 DE-Adaptive + Rust)"]
    end

    subgraph FFI["Cross-Language Bridge"]
        UNIFFI["crates/downloader-ffi (UniFFI)"]
    end

    subgraph CORE["Shared Domain Core (crates/downloader-core)"]
        SVC["DownloaderService (Public Facade + Tokio Runtime)"]
        QUEUE["QueueManager & Cancellation Registry"]
        ENGINE["DownloadEngine (yt-dlp runner + Staging Committer)"]
        COOKIES["CookieResolver (Cross-OS Browser & Profile Discovery)"]
        SIDECARS["SidecarManager (yt-dlp, ffmpeg, ffprobe, deno)"]
        STORE["SettingsStore & HistoryStore (JSON + SQLite)"]
    end

    subgraph PROCS["Managed Local Sidecar Binaries"]
        YTDLP["yt-dlp standalone binary"]
        FFMPEG["ffmpeg / ffprobe"]
        DENO["deno (JS runtime for YouTube EJS)"]
    end

    MAC -->|"XCFramework + Swift bindings"| UNIFFI
    WIN -->|"downloader_ffi.dll + C# bindings"| UNIFFI
    UNIFFI --> SVC
    LIN -->|"Direct Cargo dependency"| SVC

    SVC --> QUEUE
    SVC --> COOKIES
    SVC --> SIDECARS
    SVC --> STORE
    QUEUE --> ENGINE
    ENGINE --> COOKIES
    ENGINE --> SIDECARS
    ENGINE --> STORE

    ENGINE -->|"tokio::process (direct argv, no shell)"| YTDLP
    YTDLP -->|"invoked via --ffmpeg-location"| FFMPEG
    YTDLP -->|"invoked via --js-runtimes deno"| DENO
```

---

## 2. Monorepo & Workspace Layout

```text
downloader/
├── AGENTS.md
├── CLAUDE.md
├── README.md
├── IMPLEMENTATION.md
├── TODO.md                            # Open tasks by platform
├── CHANGELOG.md                       # User-facing change log; source of release notes
├── Cargo.toml                         # Cargo workspace: downloader-core, downloader-ffi, apps/linux
├── Cargo.lock
├── rust-toolchain.toml                # Pinned stable Rust channel & components
├── crates/
│   ├── downloader-core/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs                 # Public API exports
│   │       ├── service.rs             # DownloaderService (owns Tokio runtime + broadcast/listener bus)
│   │       ├── models.rs              # Domain DTOs (DownloadTarget, Request, JobSnapshot, Settings, Events)
│   │       ├── error.rs               # CoreError taxonomy + user-actionable message mapper
│   │       ├── config.rs              # OS paths (XDG/AppData/AppSupport) + atomic settings.json store
│   │       ├── history.rs             # SQLite download history repository (rusqlite)
│   │       ├── cookies/
│   │       │   ├── mod.rs             # CookieSource, build_cookie_source, supported_browsers
│   │       │   ├── specs.rs           # BrowserSpec registry (Firefox, Chromium family, Safari)
│   │       │   └── discovery.rs       # Profile discovery (native, Snap, Flatpak, newest mtime)
│   │       ├── app_update/
│   │       │   ├── mod.rs             # AppUpdater: GitHub release check, verified download, state machine
│   │       │   ├── install.rs         # Install-target detection + macOS bundle swap / Windows Inno / Linux AppImage
│   │       │   └── tests.rs           # Incl. end-to-end local-HTTP check → download → verify → install
│   │       ├── sidecars/
│   │       │   ├── mod.rs             # SidecarManager, readiness probe, resolved paths
│   │       │   ├── manifest.rs        # Known release channels, asset names, SHA-256 verification
│   │       │   └── updater.rs         # Atomic yt-dlp self-update with rollback & version checks
│   │       ├── engine/
│   │       │   ├── mod.rs             # DownloadEngine orchestrator
│   │       │   ├── args.rs            # yt-dlp argv builder (YouTube MP4/MP3, Instagram, cookies, EJS)
│   │       │   ├── progress.rs        # Structured stdout progress/hook parser + ANSI stripping
│   │       │   ├── staging.rs         # Per-job staging dir + collision-free _unique_stem atomic move
│   │       │   ├── process.rs         # Cross-platform process-tree termination (Unix PGID / Win Job Object)
│   │       │   └── hints.rs           # Actionable error enrichment (locked Chrome DB, DPAPI, FDA, missing binary)
│   │       └── queue/
│   │           ├── mod.rs             # QueueManager (FIFO queue, concurrency=1 default, cancel, retry, clear)
│   │           └── state.rs           # JobState transitions & in-memory ring buffer of logs
│   └── downloader-ffi/
│       ├── Cargo.toml                 # cdylib + staticlib for Swift & C#
│       ├── uniffi.toml                # Swift & C# module naming / custom bindings config
│       └── src/
│           ├── lib.rs                 # UniFFI scaffolding & DownloaderClient facade
│           ├── types.rs               # FFI-safe DTOs, enums, errors
│           └── callback.rs            # UniFFI EventListener foreign trait
├── apps/
│   ├── macos/                         # See docs/platforms/MACOS.md
│   ├── windows/                       # See docs/platforms/WINDOWS.md
│   └── linux/                         # See docs/platforms/LINUX.md
├── scripts/
│   ├── gen-swift-bindings.sh          # Builds universal XCFramework + Swift bindings
│   ├── check-macos-deno.sh            # Offline JavaScript smoke test for the bundled runtime
│   ├── install-macos.sh               # One-step macOS Release build, sidecar bundle, sign & install to /Applications
│   ├── gen-csharp-bindings.ps1        # Builds Windows DLL + C# bindings via uniffi-bindgen-cs
│   ├── ui-stress-test.ps1             # Runs live Windows WinUI 3 UI stress test suite & layout audit
│   ├── fetch-sidecars.py              # Downloads & verifies yt-dlp, ffmpeg, deno for CI/dev bundling
│   ├── bump-version.py                # Bumps/verifies the app version in every version-bearing file
│   └── check-doc-links.py             # Validates relative Markdown links across docs/
└── .github/
    └── workflows/
        ├── core-ci.yml                # Rust clippy, fmt, unit/integration tests on macOS/Win/Linux
        ├── macos.yml                  # SwiftUI build, unit tests, DMG (notarized when signing secrets set)
        ├── windows.yml                # WinUI 3 build, C# tests, Inno Setup / portable ZIP
        ├── linux.yml                  # GTK4 build, tests, Flatpak & AppImage
        └── release.yml                # Tagged multi-platform release publishing
```

---

## 3. Core Lifecycle & Data Flow

### 3.1 Startup Sequence
1. Native UI boots and instantiates `DownloaderClient` (or `DownloaderService` directly on Linux), passing:
   - `bundled_bin_dir`: Platform-specific path to bundled sidecars (e.g., `Contents/Resources/bin` on macOS, `<app_dir>\bin` on Windows, `/app/bin` or `<app_dir>/bin` on Linux).
   - `event_listener`: Callback interface to push state updates to the UI thread.
2. `DownloaderService` initializes its dedicated multi-threaded Tokio runtime (`rt`), loads `settings.json`, opens `history.db`, and runs an asynchronous sidecar readiness probe (`yt-dlp --version`, `ffmpeg -version`, `deno --version`).
3. The UI immediately renders the saved output directory, theme preference, recent history, and sidecar readiness badge (`Ready` / `Updating` / `Missing Tool`).

### 3.2 Download Execution Flow

```mermaid
sequenceDiagram
    participant UI as Native UI (Main Thread)
    participant SVC as DownloaderService (Rust)
    participant Q as QueueManager
    participant ENG as DownloadEngine
    participant PROC as yt-dlp (+ deno + ffmpeg)
    participant FS as Output Dir & Staging Dir

    UI->>SVC: enqueue_download(DownloadRequest)
    SVC->>SVC: Validate URL, target, resolution, cookies, output_dir
    SVC->>SVC: Persist output_dir in settings.json
    SVC->>Q: Push Job (state: Queued)
    Q-->>UI: Event::JobUpdated(snapshot)

    Q->>ENG: Pop next job (state: Preparing)
    opt Firefox cookies selected on macOS
        ENG->>FS: Check profile metadata and report missing or blocked access before launch
    end
    ENG->>FS: Create <output_dir>/.downloader-tmp/<job_id>/
    ENG->>PROC: Spawn yt-dlp (argv, staging cwd, structured progress, macOS/Linux YouTube before_dl & after_move prints)
    loop Streaming stdout & stderr
        PROC-->>ENG: Structured progress line / warning / error
        ENG-->>UI: JobUpdated (progress <= 10 Hz, immediate item/phase changes) & JobLogAppended
    end
    loop For each completed media file (supports playlists & carousels)
        PROC-->>ENG: __UD_FILE__ staged_path
        ENG->>FS: Compute unique stem (same, same1, same2...) & atomic rename to output_dir
        ENG-->>UI: Event::FileCommitted(final_path)
    end
    PROC-->>ENG: Exit code 0
    ENG->>FS: Remove staging dir
    ENG->>SVC: Record completed entry in history.db
    ENG-->>UI: Event::JobUpdated(state: Completed, output_files)
```

---

## 4. Job State Machine

Every queued download follows a strict, deterministic state machine shared identically across all three platforms:

```mermaid
stateDiagram-v2
    [*] --> Queued: enqueue_download()
    Queued --> Preparing: worker picks up job
    Queued --> Cancelled: cancel_job()

    Preparing --> Downloading: first yt-dlp progress event
    Preparing --> Cancelled: cancel_job()
    Preparing --> Failed: validation / spawn / yt-dlp error

    Downloading --> Processing: yt-dlp finished download (merging / MP3 convert)
    Downloading --> Cancelled: cancel_job()
    Downloading --> Failed: network / auth / extractor error

    Processing --> Completed: all files committed & exit_code == 0
    Processing --> Preparing: next playlist entry on macOS/Linux
    Processing --> Cancelled: cancel_job()
    Processing --> Failed: ffmpeg / rename / exit_code != 0

    Failed --> Queued: retry_job()
    Cancelled --> Queued: retry_job()
    Completed --> [*]
```

---

## 5. Concurrency, Threading & UI Responsiveness

1. **Never Block UI Main Threads**:
   - All FFI methods exposed by `downloader-ffi` are either fast synchronous calls (in-memory reads, validation, enqueuing) or fire-and-forget triggers that immediately return a `JobId` / snapshot while heavy I/O runs on `downloader-core`'s internal Tokio runtime.
2. **Push-Based Events (No Polling)**:
   - Unlike the legacy FastAPI prototype which polled `/api/downloads/current` every 750ms, the native app uses **push events** (`DownloaderEventListener`).
   - Progress events are throttled inside `downloader-core` (at most **10 updates/sec** per active job, while phase transitions and terminal states are always emitted immediately unthrottled).
   - Each platform UI marshals incoming listener callbacks onto its own main/UI thread:
     - macOS: `Task { @MainActor in ... }`
     - Windows: `DispatcherQueue.TryEnqueue(...)`
     - Linux: `glib::MainContext::default()` via `async-channel` / `glib::spawn_future_local`
3. **Default Concurrency = 1 Active Download**:
   - The queue supports unlimited queued items (`Queued`), executing **1 active download at a time** by default to avoid YouTube/Instagram rate-limiting and disk contention.
   - Concurrency is modeled as a `usize` setting (`max_concurrent_downloads`, default `1`, bounded `1..=3`) so multi-concurrent execution can be enabled cleanly without re-architecting the queue.
4. **In-Memory Log Ring Buffer**:
   - Each active/recent job retains up to `2,000` ANSI-stripped log lines in memory so massive playlists cannot cause unbounded RAM growth in the UI.

---

## 6. Error Taxonomy

`downloader-core` returns structured errors (`CoreError`) mapped to clean UI states and actionable recovery copy:

| Error Code | Trigger | User Experience |
|---|---|---|
| `InvalidUrl` | Empty URL or URL does not match selected target host rules | Inline form validation message (never enters queue) |
| `InvalidOptions` | Mutually exclusive cookie sources, invalid resolution, missing `cookie_file` | Inline form validation message |
| `OutputDirectoryUnavailable` | Output folder cannot be created or is not writable | Inline error + prompt to pick another folder |
| `SidecarMissing` / `SidecarCorrupt` | `yt-dlp`, `ffmpeg`, or `deno` missing or fails verification | Banner / status badge with one-click Repair/Download action |
| `CookieDatabaseLocked` | Chromium browser holds exclusive lock on `Cookies` DB | Actionable hint: close browser completely & retry, or switch to Firefox / `cookies.txt` |
| `CookieDecryptionFailed` | Windows DPAPI or macOS Keychain/Full Disk Access denial | OS-specific hint (see [COOKIES_AND_AUTH.md](specs/COOKIES_AND_AUTH.md)) |
| `ExtractorFailed` | `yt-dlp` non-zero exit (geo-block, login required, age gate, private post, 403) | Job enters `Failed` state with cleaned error summary + hint (e.g., suggest enabling Firefox cookies if Instagram login required or YouTube bot check) + Retry button |
| `Cancelled` | User cancelled active/queued job | Job enters `Cancelled` state; staging dir cleaned; Retry available |
| `InternalIo` | Disk full, cross-device rename failure, unexpected OS error | Job enters `Failed` state with sanitized OS reason |

---

## 7. Security & Privacy Boundaries

- **No Shell Execution**: Subprocesses always spawn directly with explicit argument arrays (`Command::new(bin).args(...)`).
- **Cookie Isolation**: `downloader-core` never reads, decrypts, logs, or stores cookie values; it resolves profile paths and passes safe arguments to `yt-dlp`.
- **Integrity-Verified Self-Updates**: Any downloaded `yt-dlp` update is verified against upstream `SHA2-256SUMS` over HTTPS before replacing the active binary atomically.
- **No Telemetry / No Network Calls Except User-Initiated Downloads & Opt-In Tool Updates**: The app makes zero analytics or background tracking calls.

---

## 8. Specification Map

- [Open platform tasks](../TODO.md)
- Download engine, staging & playlist naming: [docs/specs/DOWNLOAD_ENGINE.md](specs/DOWNLOAD_ENGINE.md)
- Cross-platform browser cookies & OS auth: [docs/specs/COOKIES_AND_AUTH.md](specs/COOKIES_AND_AUTH.md)
- Bundled & self-updating sidecars: [docs/specs/SIDECAR_BINARIES.md](specs/SIDECAR_BINARIES.md)
- Config & history storage: [docs/specs/SETTINGS_AND_STORAGE.md](specs/SETTINGS_AND_STORAGE.md)
- UniFFI API contract: [docs/specs/FFI_CONTRACT.md](specs/FFI_CONTRACT.md)
- Shared UI/UX design system: [docs/specs/UI_UX_SPEC.md](specs/UI_UX_SPEC.md)
- In-app self-update (release check, verified download, per-platform install): [docs/specs/APP_UPDATES.md](specs/APP_UPDATES.md) · [ADR-0003](decisions/0003-core-owned-app-self-update.md)
- Versioning, changelog & release pipeline: [docs/specs/RELEASES_AND_VERSIONING.md](specs/RELEASES_AND_VERSIONING.md) · [CHANGELOG.md](../CHANGELOG.md)
- Platform architectures: [MACOS.md](platforms/MACOS.md) · [WINDOWS.md](platforms/WINDOWS.md) · [LINUX.md](platforms/LINUX.md)
- Third-party licenses & sidecar compliance: [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md)
