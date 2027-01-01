# CLAUDE.md — Claude Code Instructions

> **Primary Handbook**: Read and follow [AGENTS.md](AGENTS.md) in full before making any changes. If anything conflicts, `AGENTS.md` and the active specs under `docs/` are the source of truth.

## Core Mandate: Keep Specs & Architecture Continuously Up to Date

This project maintains a living documentation architecture. **You are required to keep all Markdown specs, platform guides, ADRs, and `IMPLEMENTATION.md` synchronized with the codebase at all times.**

### Mandatory Rules for Every Session

1. **Read First**: Before designing or writing code, inspect [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), the relevant spec(s) in `docs/specs/`, the relevant platform doc(s) in `docs/platforms/`, and [IMPLEMENTATION.md](IMPLEMENTATION.md).
2. **Update Docs on Every Change**: Whenever you add, change, rename, or remove code, FFI types, CLI flags, UI elements, settings fields, storage schemas, dependencies, or build/packaging scripts, **immediately update every affected `.md` file in the same turn/commit**. Never defer doc updates to "later".
3. **Create New `.md` Files When Warranted**:
   - Adding a new feature area or cross-cutting subsystem not covered by an existing spec? Create a new spec in `docs/specs/<UPPER_SNAKE_CASE>.md` using the required header template in `AGENTS.md`.
   - Making or reversing a non-trivial architectural or library choice? Create a new ADR in `docs/decisions/NNNN-short-title.md` and register it in `docs/decisions/README.md`.
   - Whenever you create, rename, or delete any `.md` file, update the Documentation Index in **all four** places: `AGENTS.md`, `CLAUDE.md`, `README.md`, and `docs/ARCHITECTURE.md`.
4. **Keep `IMPLEMENTATION.md` Live**: Check off completed tasks only after tests/builds pass, and document any scope adjustments or discovered OS quirks inline.
5. **Rebuild & Reinstall After Every Change**: Whenever you modify code, add a feature, fix a bug, or update assets/build configs, rebuild and reinstall the native app on the current host OS before finishing (on macOS: `./scripts/install-macos.sh` -> `/Applications/Dabbler.app`; see [AGENTS.md §5](AGENTS.md#5-mandatory-build--reinstall-after-code-changes)).

### Quick Change-to-Doc Sync Checklist

- Changed `crates/downloader-core` download flow, `yt-dlp` flags, staging/collision renaming, queue, or error formatting -> update [docs/specs/DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md).
- Changed cookie discovery, browser profiles, or OS auth troubleshooting -> update [docs/specs/COOKIES_AND_AUTH.md](docs/specs/COOKIES_AND_AUTH.md).
- Changed `yt-dlp` / `ffmpeg` / `deno` bundling, paths, checksums, or self-updates -> update [docs/specs/SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md).
- Changed `settings.json`, history DB, or OS config/data/cache directories -> update [docs/specs/SETTINGS_AND_STORAGE.md](docs/specs/SETTINGS_AND_STORAGE.md).
- Changed `crates/downloader-ffi` or UniFFI bindings -> update [docs/specs/FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md), [docs/platforms/MACOS.md](docs/platforms/MACOS.md), and [docs/platforms/WINDOWS.md](docs/platforms/WINDOWS.md).
- Changed UX flows, controls, tokens, or copy -> update [docs/specs/UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) and affected platform docs.
- Changed macOS, Windows, or Linux structure, dependencies, or packaging -> update [docs/platforms/MACOS.md](docs/platforms/MACOS.md), [docs/platforms/WINDOWS.md](docs/platforms/WINDOWS.md), or [docs/platforms/LINUX.md](docs/platforms/LINUX.md).
- Changed high-level architecture or workspace structure -> update [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [README.md](README.md).
- Made any user-facing change -> add a bullet under `## [Unreleased]` in [CHANGELOG.md](CHANGELOG.md).
- Changed app self-update logic, update banner/settings, or the Inno `IsSelfUpdate` hook -> update [docs/specs/APP_UPDATES.md](docs/specs/APP_UPDATES.md).
- Bumping a version, cutting a release, or changing release workflows/artifact names -> follow and update [docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md); change versions only with `python3 scripts/bump-version.py`.

## Project Snapshot & Architectural Rules

- **Targets (v1)**: YouTube (MP4 1080p/720p/480p, MP3 192 kbps) and Instagram (Reels, Posts, Carousels, authenticated media).
- **Architecture**: Shared Rust core (`crates/downloader-core`) managing bundled/self-updating `yt-dlp`, `ffmpeg`/`ffprobe`, and `deno` sidecars, paired with three truly native UIs:
  - macOS: SwiftUI + AppKit (`apps/macos`) via UniFFI Swift bindings.
  - Windows: WinUI 3 + C# .NET 8/9 (`apps/windows`) via `uniffi-bindgen-cs`.
  - Linux: Pure GTK4 DE-adaptive + Blueprint in Rust (`apps/linux`), linked directly to `downloader-core`.
- **Hard Guardrails**:
  - Keep all download, cookie, collision-avoidance, settings, and sidecar logic inside `crates/downloader-core` — never duplicate domain logic in Swift, C#, or GTK4 views.
  - Never invoke subprocesses through a shell; always use explicit `argv` arrays and clean up child process trees + staging folders on cancel/exit.
  - Never log or persist cookie contents.
  - Keep `uniffi` and `uniffi-bindgen-cs` versions strictly synchronized.

## Documentation Index

- [AGENTS.md](AGENTS.md) — Canonical agent rules & living-docs mandate
- [README.md](README.md) — Project overview & repo map
- [IMPLEMENTATION.md](IMPLEMENTATION.md) — Phased implementation plan & verification gates
- [TODO.md](TODO.md) — Open tasks and implementation prompts by platform
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Master architecture & concurrency model
- [docs/specs/DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) — Download engine, queue, collision-free playlists, progress & errors
- [docs/specs/COOKIES_AND_AUTH.md](docs/specs/COOKIES_AND_AUTH.md) — Cross-platform browser cookie resolution & OS auth pitfalls
- [docs/specs/SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md) — Managed `yt-dlp`, `ffmpeg`, and `deno` sidecars
- [docs/specs/SETTINGS_AND_STORAGE.md](docs/specs/SETTINGS_AND_STORAGE.md) — Config, output directory, and history persistence
- [docs/specs/FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md) — UniFFI contract for Swift & C#
- [docs/specs/UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) — Shared UI/UX flows, states, and design tokens
- [docs/specs/APP_UPDATES.md](docs/specs/APP_UPDATES.md) — In-app self-update: release check, verified download, per-platform install, banner UX
- [docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md) — Current version, SemVer bump rules, `bump-version.py`, and release procedure
- [docs/platforms/MACOS.md](docs/platforms/MACOS.md) — macOS (SwiftUI) architecture & structure
- [docs/platforms/WINDOWS.md](docs/platforms/WINDOWS.md) — Windows (WinUI 3) architecture & structure
- [docs/platforms/LINUX.md](docs/platforms/LINUX.md) — Linux (pure GTK4 DE-adaptive) architecture & structure
- [docs/decisions/README.md](docs/decisions/README.md) — ADR index and template
- [docs/decisions/0001-native-uis-and-rust-core.md](docs/decisions/0001-native-uis-and-rust-core.md) — ADR-0001: Native UIs + Rust core
- [docs/decisions/0002-pure-gtk4-de-adaptive-linux-ui.md](docs/decisions/0002-pure-gtk4-de-adaptive-linux-ui.md) — ADR-0002: Pure GTK4 DE-adaptive Linux UI (dropping Libadwaita)
- [docs/decisions/0003-core-owned-app-self-update.md](docs/decisions/0003-core-owned-app-self-update.md) — ADR-0003: Core-owned app self-update from GitHub Releases
- [docs/decisions/0004-yt-dlp-plugin-for-instagram-collections.md](docs/decisions/0004-yt-dlp-plugin-for-instagram-collections.md) — ADR-0004: yt-dlp plugin for saved Instagram collections
- [CHANGELOG.md](CHANGELOG.md) — User-facing change log; `[Unreleased]` becomes the next release notes
- [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) — Sidecar & open-source dependency license compliance notices
