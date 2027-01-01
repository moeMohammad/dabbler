# AGENTS.md — Engineering & Living Documentation Handbook

This file is the authoritative operating manual for all AI coding agents and human contributors working in this repository.

## 1. Project Mission & Non-Negotiable Architecture

**Dabbler** (formerly Snatch / Universal Downloader) is a cross-platform native desktop media downloader for **YouTube** (MP4 video at 1080p/720p/480p and MP3 audio at 192 kbps) and **Instagram** (Reels, Posts, Carousels, and cookie-authenticated media), evolved from an earlier local web-UI Python prototype (not published in this repository).

Every agent must preserve these core architectural invariants:

1. **Shared Rust Core (`crates/downloader-core`)**: All business logic lives in Rust — URL validation, download orchestration, multi-item queue & cancellation, `yt-dlp` invocation, collision-free playlist & filename resolution, cross-platform browser cookie discovery, sidecar binary management (`yt-dlp`, `ffmpeg`, `ffprobe`, `deno`), ANSI log sanitization, error hint enrichment, settings persistence, and history storage.
2. **Thin Truly Native Platform UIs**:
   - **macOS (`apps/macos`)**: SwiftUI + AppKit bridges, consuming `crates/downloader-ffi` via UniFFI (`DownloaderCoreFFI.xcframework` + generated Swift package).
   - **Windows (`apps/windows`)**: WinUI 3 (Windows App SDK, unpackaged self-contained .NET 8/9 C#), consuming `crates/downloader-ffi` via `uniffi-bindgen-cs` (`downloader_ffi.dll` + generated C# bindings).
   - **Linux (`apps/linux`)**: Pure GTK4 DE-adaptive + Blueprint (`.blp`) written in Rust, linking `crates/downloader-core` directly as a Cargo workspace dependency (zero FFI overhead, zero Libadwaita dependency).
3. **Zero Python Dependency for End Users**: Never introduce a Python runtime requirement. Media extraction runs through managed standalone `yt-dlp`, `ffmpeg`/`ffprobe`, and `deno` binaries overseen by `downloader-core`.
4. **No Duplicated Domain Logic in UIs**: Swift, C#, and GTK4 layers must **never** construct `yt-dlp` arguments, discover browser cookie paths, resolve filename collisions, parse `yt-dlp` progress strings, or read/write `settings.json` directly. They call `downloader-core` / `downloader-ffi` exclusively.
5. **v1 Source Scope**: YouTube and Instagram only. Keep the internal source enum/registry clean and extensible, but do **not** add extra sites (e.g., Vimeo, TikTok, VK) unless explicitly requested and specified first in `docs/specs/DOWNLOAD_ENGINE.md`.

---

## 2. Mandatory Living-Documentation Protocol

**Documentation in this repository is treated as source code, not an afterthought.** Out-of-date specs or architecture files are considered bugs.

### Rule A — Read Specs Before Changing Code
Before writing or modifying code in any area, read:
1. `docs/ARCHITECTURE.md` (overall system boundaries and invariants).
2. The relevant specification(s) in `docs/specs/`.
3. The relevant platform guide(s) in `docs/platforms/` if touching macOS, Windows, or Linux UI/packaging.
4. `IMPLEMENTATION.md` to confirm phase dependencies and verification criteria.

### Rule B — Update Existing Markdown Files on Every Change
Whenever you modify code, schemas, FFI contracts, CLI flags, UI controls, packaging, dependencies, or project layout, you **MUST** update all affected Markdown files **in the same task / commit / PR** before declaring the task complete.

Use the **Change-to-Doc Sync Matrix** below to determine which files must be updated:

| What Changed | Required Markdown Updates |
|---|---|
| Monorepo layout, crates, apps, threading, or system boundaries | `docs/ARCHITECTURE.md`, `README.md`, and affected `docs/platforms/*.md` |
| `yt-dlp` flags, format selectors, staging/collision-free naming, queue rules, cancellation, progress parsing, or error hints | `docs/specs/DOWNLOAD_ENGINE.md` |
| Browser cookie discovery, Snap/Flatpak/OS paths, DPAPI/Keychain/FDA behavior, or legacy `cookies.txt` handling | `docs/specs/COOKIES_AND_AUTH.md` |
| Sidecar binary resolution, bundling, SHA-256 verification, auto-updating, or `deno`/`ffmpeg`/`yt-dlp` versions | `docs/specs/SIDECAR_BINARIES.md` |
| Config file path, `settings.json` schema, history SQLite/JSON schema, or theme/output-dir defaults | `docs/specs/SETTINGS_AND_STORAGE.md` |
| Any exported Rust type, enum variant, error variant, method signature, callback, or UniFFI version pin | `docs/specs/FFI_CONTRACT.md` (and platform binding sections in `docs/platforms/MACOS.md`, `WINDOWS.md`) |
| Shared screens, tabs, controls, states, copy, design tokens, keyboard shortcuts, or accessibility requirements | `docs/specs/UI_UX_SPEC.md` and affected `docs/platforms/*.md` |
| macOS files, SwiftPM/Xcode targets, entitlements, notarization, DMG/Homebrew, or Sparkle updates | `docs/platforms/MACOS.md` |
| Windows files, `.csproj` config, WinUI 3 controls, C# bindings, MSIX/Inno Setup/winget, or SmartScreen | `docs/platforms/WINDOWS.md` |
| Linux files, pure-GTK4 widgets, DE adaptation, Blueprint templates, XDG portals, AppImage | `docs/platforms/LINUX.md` |
| Completing a milestone, adding a phase, changing scope, or deviating from planned sequencing | `IMPLEMENTATION.md` |
| Any user-facing change (feature, fix, removal, behaviour or UI change, bundled sidecar version) | Add a bullet under `## [Unreleased]` in `CHANGELOG.md` |
| App self-update logic, update banner/settings UX, update feed, or the Inno `IsSelfUpdate` hook | `docs/specs/APP_UPDATES.md` |
| Versioning policy, version-bearing files, release workflows, artifact names, or release steps | `docs/specs/RELEASES_AND_VERSIONING.md` (and `scripts/bump-version.py` `VERSION_FILES` if a file embeds the version) |
| Adding, renaming, or removing any `.md` document | Update the Documentation Index in `AGENTS.md`, `CLAUDE.md`, `README.md`, and `docs/ARCHITECTURE.md` |
| Any significant architectural trade-off or technology change | Add a new ADR in `docs/decisions/NNNN-short-title.md` and list it in `docs/decisions/README.md` |

### Rule C — Create New Markdown Specs When Needed
Create a **new** Markdown file whenever:
- A new subsystem or cross-cutting feature is introduced that does not cleanly belong inside an existing spec (for example: `docs/specs/CLIPBOARD_WATCHER.md`, `docs/specs/NOTIFICATIONS_AND_TRAY.md`, `docs/specs/TESTING_AND_CI.md`, `docs/specs/SUBTITLES_AND_METADATA.md`).
- A new target platform or distribution channel requires substantial standalone detail.
- A major architectural decision is made or reversed (create an ADR in `docs/decisions/`).

#### Required Header for Every New Spec File
Place new specs in `docs/specs/<UPPER_SNAKE_CASE>.md` and include this metadata block at the top:

```markdown
# <Spec Title>

- **Status**: Draft | Active | Superseded
- **Last Updated**: YYYY-MM-DD
- **Scope**: <crates / apps / platforms covered>
- **Related Docs**: <relative links to ARCHITECTURE.md and sibling specs>
```

After creating a new `.md` file, immediately register it in:
1. Section 3 (**Documentation Index**) of `AGENTS.md`.
2. The Documentation Index in `CLAUDE.md`.
3. `README.md`.
4. `docs/ARCHITECTURE.md` (if architectural).

### Rule D — Keep `IMPLEMENTATION.md` Accurate
- Mark tasks `[x]` only when implemented **and** verified with automated tests/checks.
- If implementation reveals a constraint that changes the plan (e.g., an upstream `yt-dlp` or OS API quirk), update both the relevant spec and `IMPLEMENTATION.md` immediately and explain the rationale.

### Rule E — Maintain `TODO.md`
- Keep open tasks under the appropriate macOS, Windows or Linux heading in [TODO.md](TODO.md). Preserve all three headings even when empty.
- Once a task is implemented and verified against its acceptance criteria on the affected platform, delete that item and its prompt in the same change. Keep partial or unverified tasks open. Record verification in the work summary.

---

## 3. Documentation Index

| Document | Purpose |
|---|---|
| [README.md](README.md) | Project overview, quick navigation, repository tree, and developer entrypoints |
| [AGENTS.md](AGENTS.md) | Canonical agent operating manual, invariants, and living-documentation protocol |
| [CLAUDE.md](CLAUDE.md) | Claude Code instructions enforcing `AGENTS.md` and documentation sync discipline |
| [IMPLEMENTATION.md](IMPLEMENTATION.md) | Phased build roadmap (Phases 0–7), migration checklist from the legacy Python prototype, and verification gates |
| [TODO.md](TODO.md) | Open tasks and implementation prompts by platform |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Master system architecture, workspace layout, data flow, state machine, concurrency, and error model |
| [docs/specs/DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) | `yt-dlp` command assembly (YouTube MP4/MP3, Instagram), collision-free staging/renaming, queue, cancellation, progress parsing, ANSI stripping, error hints |
| [docs/specs/COOKIES_AND_AUTH.md](docs/specs/COOKIES_AND_AUTH.md) | Cross-platform browser cookie resolution (Firefox default + Chromium/Safari/Snap/Flatpak + Netscape `cookies.txt`) and OS permission constraints |
| [docs/specs/SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md) | Managed `yt-dlp`, `ffmpeg`/`ffprobe`, and `deno` sidecars: discovery, bundling, checksum verification, and safe self-updates |
| [docs/specs/SETTINGS_AND_STORAGE.md](docs/specs/SETTINGS_AND_STORAGE.md) | OS config/data/cache paths, atomic `settings.json` persistence, download history storage, and schema migrations |
| [docs/specs/FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md) | UniFFI surface between `downloader-core` and Swift (macOS) / C# (Windows), version pinning, and threading rules |
| [docs/specs/UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) | Cross-platform UX flows, screens, controls, states, accessibility, keyboard shortcuts, and light/dark design tokens |
| [docs/specs/APP_UPDATES.md](docs/specs/APP_UPDATES.md) | In-app self-update: GitHub Releases check, SHA-256-verified download, per-platform install (macOS bundle swap, Windows silent Inno, Linux AppImage), state machine, banner/settings UX |
| [docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md) | Current version, SemVer rules (which changes bump MAJOR/MINOR/PATCH), version-bearing files, `scripts/bump-version.py`, release-candidate flow, and the tag-driven release pipeline |
| [docs/platforms/MACOS.md](docs/platforms/MACOS.md) | macOS SwiftUI + AppKit project structure, XCFramework integration, HIG conventions, signing/notarization, DMG/Homebrew/Sparkle |
| [docs/platforms/WINDOWS.md](docs/platforms/WINDOWS.md) | Windows WinUI 3 + C# (.NET 8/9) project structure, UniFFI C# bindings, Mica/Fluent UX, unpackaged self-contained packaging, Inno Setup/winget |
| [docs/platforms/LINUX.md](docs/platforms/LINUX.md) | Linux pure-GTK4 DE-adaptive + Blueprint Rust project structure, direct core linking, XDG portals, AppImage packaging |
| [docs/decisions/README.md](docs/decisions/README.md) | Architecture Decision Records (ADR) index and template |
| [docs/decisions/0001-native-uis-and-rust-core.md](docs/decisions/0001-native-uis-and-rust-core.md) | ADR-0001: Truly native per-OS UIs with shared Rust core and managed sidecars |
| [docs/decisions/0002-pure-gtk4-de-adaptive-linux-ui.md](docs/decisions/0002-pure-gtk4-de-adaptive-linux-ui.md) | ADR-0002: Pure GTK4 DE-adaptive Linux UI (dropping Libadwaita for native KDE/GNOME/XFCE/Tiling adaptation) |
| [docs/decisions/0003-core-owned-app-self-update.md](docs/decisions/0003-core-owned-app-self-update.md) | ADR-0003: Core-owned app self-update from GitHub Releases (instead of Sparkle/WinSparkle/AppImageUpdate) |
| [docs/decisions/0004-yt-dlp-plugin-for-instagram-collections.md](docs/decisions/0004-yt-dlp-plugin-for-instagram-collections.md) | ADR-0004: yt-dlp plugin for saved Instagram collections (instead of calling Instagram from Rust) |
| [CHANGELOG.md](CHANGELOG.md) | User-facing change log (Keep a Changelog); `[Unreleased]` entries become each release's notes |
| [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) | Licensing & compliance notices for bundled sidecars (`yt-dlp`, `ffmpeg`, `deno`) and Rust/UI dependencies |

---

## 4. Engineering & Security Guardrails

- **Security & Privacy for Cookies**:
  - Never copy, log, print, or persist raw cookie contents or decrypted cookie values into activity logs, crash dumps, or history files.
  - Only log the cookie source label (e.g., `Using browser cookies from: firefox` or resolved profile path) just as the legacy Python prototype did.
  - Validate user-supplied `cookie_file` paths exist and are regular readable files before spawning `yt-dlp`.
- **Safe Subprocess Execution**:
  - Never pass user URLs, paths, or filenames through a shell (`sh -c`, `cmd /C`, `PowerShell`). Always spawn sidecar binaries directly via `argv` arrays (`tokio::process::Command`).
  - Always terminate child process trees cleanly on job cancellation or app exit (process groups on Unix, Job Objects on Windows) and delete ephemeral staging directories.
- **UniFFI Version Pinning**:
  - `uniffi` in `Cargo.toml` and `uniffi-bindgen-cs` (`vX.Y.Z+vA.B.C`) MUST stay strictly version-aligned. Never bump `uniffi` without verifying a matching `uniffi-bindgen-cs` tag exists and updating `docs/specs/FFI_CONTRACT.md`.
- **Cross-Platform Path Hygiene**:
  - Never hardcode `/` or `\` separators or `~/Downloads` assumptions in Rust or platform code. Use `directories` / OS APIs and `std::path::PathBuf`, and respect OS case-sensitivity rules during filename collision checks.

---

## 4a. Versioning & Releases

All versioning and release work follows **[docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md)** — read it before bumping a version, tagging, or touching release workflows. In short:

- One SemVer version for the whole product, sourced from `[workspace.package].version` in `Cargo.toml` (`python3 scripts/bump-version.py current`).
- Never hand-edit version numbers: run `python3 scripts/bump-version.py patch|minor|major`, which updates every version-bearing file, the macOS build number, AppStream metainfo, and `CHANGELOG.md`.
- Pick the bump level from the spec's rules (pre-1.0: features/breaking → MINOR, fixes → PATCH); state your reasoning.
- Record every user-facing change under `## [Unreleased]` in `CHANGELOG.md` as you make it.
- PRs don't build installers unless they touch packaging files, so check that `main` is green before tagging a release.
- Releases are cut only when the owner asks; pushing a `v*` tag publishes binaries publicly.

---

## 5. Mandatory Build & Reinstall After Code Changes

Whenever you make **any** code change, add a feature, fix a bug, update UI/assets, or modify core/FFI behavior, you **MUST rebuild and reinstall the native app on the current host platform** before declaring the task complete so the user's installed app immediately reflects the latest build:

- **macOS**: Run `./scripts/install-macos.sh` (fetches any missing bundled sidecars, rebuilds the Rust UniFFI XCFramework & Swift bindings, regenerates `Dabbler.xcodeproj`, compiles the Release `Dabbler.app`, signs bundled sidecars, quits any running copy, and reinstalls to `/Applications/Dabbler.app` — or `~/Applications/Dabbler.app` if `/Applications` is not writable).
- **Windows**: Run `pwsh scripts/gen-csharp-bindings.ps1`, publish the unpackaged self-contained WinUI 3 build (`dotnet publish apps/windows/src/UniversalDownloader/UniversalDownloader.csproj -c Release -r win-x64 --self-contained true`), and update the user's installed copy in `%LOCALAPPDATA%\Programs\Dabbler` (or re-run the Inno Setup installer).
- **Linux**: Run `cargo build --release -p universal-downloader-linux` and reinstall the updated `dabbler` binary / desktop assets into the user's local install target (e.g., `~/.local/bin` or AppImage).

*(Pure documentation-only edits that do not change any source code, assets, build configs, or sidecars do not require a rebuild/reinstall.)*

---

## 6. Agent Definition of Done Checklist

Before finishing **any** task in this repository, verify every box:

- [ ] Code changes respect the architectural boundary (domain logic in `downloader-core`, thin native UIs per OS).
- [ ] Unit/integration tests cover new or modified behavior and pass locally (or platform-specific checks are documented if running on another OS).
- [ ] **App rebuilt & reinstalled locally** on the current host OS (e.g., `./scripts/install-macos.sh` on macOS) whenever code, assets, or build configs changed.
- [ ] All affected spec and architecture `.md` files listed in the **Change-to-Doc Sync Matrix** have been updated to match the exact current behavior.
- [ ] If a new subsystem, contract, or major decision was added, a new `.md` spec or ADR was created and registered in `AGENTS.md`, `CLAUDE.md`, `README.md`, and `docs/ARCHITECTURE.md`.
- [ ] `IMPLEMENTATION.md` progress checkboxes and notes accurately reflect what was completed or changed.
- [ ] User-facing changes have a `CHANGELOG.md` `[Unreleased]` entry; version numbers were changed only via `scripts/bump-version.py`.
- [ ] All relative Markdown links between docs remain valid.
