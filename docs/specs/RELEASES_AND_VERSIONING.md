# Releases & Versioning

- **Status**: Active
- **Last Updated**: 2026-12-26
- **Scope**: Version numbers across `crates/*`, `apps/macos`, `apps/windows`, `apps/linux`; `CHANGELOG.md`; `scripts/bump-version.py`; `.github/workflows/release.yml` and the platform build workflows it calls
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md), [CHANGELOG.md](../../CHANGELOG.md), [MACOS.md](../platforms/MACOS.md), [WINDOWS.md](../platforms/WINDOWS.md), [LINUX.md](../platforms/LINUX.md), [SIDECAR_BINARIES.md](SIDECAR_BINARIES.md)

This document is the complete playbook for versioning and releasing Dabbler. An agent asked to "cut a release", "bump the version" or "ship this" should be able to do the whole job from here.

---

## 1. Current State

- **Current Version**: `0.2.3`
- **Latest stable release**: [v0.2.2](https://github.com/moeMohammad/dabbler/releases/tag/v0.2.2) (2026-12-26)
- **Source of truth**: `[workspace.package].version` in the root `Cargo.toml`. Print it with `python3 scripts/bump-version.py current`. The "Current Version" line above is rewritten by the bump script; update the "Latest stable release" line by hand after each stable release is published.
- **Phase**: pre-1.0 (`0.y.z`). See §3.2 for what that changes.

---

## 2. Version Scheme

- **Semantic Versioning** `MAJOR.MINOR.PATCH` (<https://semver.org>).
- **One version for the whole product.** The Rust crates, the macOS, Windows and Linux apps, the installer and the release all share one number. Never version a platform separately, even if a release only changes one platform.
- **Git tags**: `vX.Y.Z` for stable releases, `vX.Y.Z-rc.N` for release candidates (`N` starts at 1). Tags are always created on `main`.
- **Pre-release suffixes live only in the tag.** Files always carry plain `X.Y.Z` (Windows `AssemblyVersion` cannot hold a suffix). `v0.2.0-rc.1`, `v0.2.0-rc.2` and `v0.2.0` are all built from commits whose files say `0.2.0`. The bump script refuses suffixed input.
- **Any tag containing `-` is published as a GitHub pre-release.** It never becomes "Latest", so the repo's sidebar and `releases/latest` keep pointing at the newest stable version.
- **macOS build number** (`CURRENT_PROJECT_VERSION` → `CFBundleVersion`) is a monotonically increasing integer that the bump script increments on every bump. Never reset or decrement it.
- **Dev/CI builds** that aren't from a tag are labelled `<current version>-dev.<run>` (Linux/macOS) or `<current version>` (Windows) by the platform workflows. They're never published. A newer push to the same PR cancels the older run. A run on `main` always finishes once started, but one still waiting is replaced by a newer push, so an intermediate `main` commit can show as cancelled. Release builds are never cancelled this way.

---

## 3. Choosing the Bump

Decide from the `## [Unreleased]` entries in `CHANGELOG.md` (and `git log v<last>..HEAD` if the changelog is incomplete). The **largest** change wins.

### 3.1 Rules (from 1.0.0 onward)

| Bump | When | Examples in Dabbler |
|---|---|---|
| **MAJOR** | Users lose something or must act on upgrade | Dropping a supported OS version, architecture or platform; removing a source site or output format; a `settings.json` / history migration that can't read old data or loses user settings; changing the default output location so existing setups break; renaming the app or bundle ID |
| **MINOR** | New capability, backwards compatible | A new source site (after it's specified in `DOWNLOAD_ENGINE.md`); a new format or quality option; a new setting, screen or sidebar view; a new platform/arch build (e.g. Linux `aarch64`, Windows `arm64`); a new distribution channel (winget, Homebrew); a noticeable UX redesign; raising the minimum OS while keeping all platforms |
| **PATCH** | Fixes and invisible improvements | Bug and crash fixes; fixes for upstream site changes (YouTube/Instagram extraction); bumping bundled `yt-dlp` / `ffmpeg` / `deno` versions; copy, translation, icon or styling tweaks; performance; error-hint wording; security fixes that don't change behaviour |
| **No release** | Nothing a user would notice | Docs-only, CI-only, tests-only, refactors with identical behaviour, dev scripts |

Notes:
- The UniFFI surface (`downloader-ffi`) is internal: the bindings ship inside each app, so FFI changes never drive the bump by themselves. Judge by what users see.
- A security fix ships as a PATCH on its own even if other work is pending, unless the pending work is ready too.
- When unsure between two levels, pick the higher one and say why.

### 3.2 Pre-1.0 adjustment (current phase)

While the version is `0.y.z`, shift every rule down one level:

| Change type | Pre-1.0 bump |
|---|---|
| Would be MAJOR | **MINOR** (`0.1.4` → `0.2.0`) |
| Would be MINOR | **MINOR** (`0.1.4` → `0.2.0`) |
| Would be PATCH | **PATCH** (`0.1.4` → `0.1.5`) |

So pre-1.0: new features *and* breaking changes bump MINOR; everything else bumps PATCH. Never bump to `1.0.0` without the owner's explicit decision.

### 3.3 Criteria for 1.0.0 (owner decides)

Suggested bar, not automatic: signed and notarized macOS build, clean-machine install verified on all three platforms, `settings.json` schema considered stable, and in-app update path (Sparkle / installer update check) in place.

---

## 4. CHANGELOG.md Conventions

- Format: [Keep a Changelog 1.1](https://keepachangelog.com/en/1.1.0/). Sections in this order, only when non-empty: `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`.
- **Every user-facing change adds a bullet under `## [Unreleased]` in the same commit.** No-release changes (§3.1) don't get entries.
- Write for users, not developers: "Fixed Instagram carousels downloading only the first image", not "fix idx bug in carousel parser". Prefix platform-specific entries with the platform: `- **Windows**: …`.
- Mark breaking changes with `**Breaking:**` at the start of the bullet so the bump decision is obvious.
- `scripts/bump-version.py` turns `[Unreleased]` into `## [X.Y.Z] - YYYY-MM-DD` and maintains the compare links at the bottom. It refuses to bump if `[Unreleased]` is empty.
- The release workflow publishes the `[X.Y.Z]` section as the "What's changed" part of the GitHub release notes (release candidates use the same section).

---

## 5. Version-Bearing Files

All of these are rewritten by `scripts/bump-version.py`. Never hand-edit one without the others; `python3 scripts/bump-version.py --check` verifies they agree.

| File | Field |
|---|---|
| `Cargo.toml` | `[workspace.package].version` (inherited by `downloader-core`, `downloader-ffi`, and `apps/linux` via `version.workspace = true`) |
| `Cargo.lock` | workspace crate versions (refreshed with `cargo update --workspace --offline`) |
| `apps/macos/project.yml` | `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION` (build number, +1 per bump) |
| `apps/windows/Directory.Build.props` | `Version`, `AssemblyVersion` (`X.Y.Z.0`), `FileVersion` (`X.Y.Z.0`) |
| `apps/windows/src/UniversalDownloader/app.manifest` | `assemblyIdentity version` (`X.Y.Z.0`) |
| `apps/windows/installer/UniversalDownloader.iss` | default `MyAppVersion` (CI overrides it with the tag version) |
| `apps/linux/data/io.github.moemohammad.Dabbler.metainfo.xml.in` | a new `<release>` entry is prepended (history is kept) |
| `CHANGELOG.md` | `[Unreleased]` → `[X.Y.Z] - date` |
| `docs/specs/RELEASES_AND_VERSIONING.md` | "Current Version" line in §1 |

If you add a file that embeds the version, add it to `VERSION_FILES` in `scripts/bump-version.py` and to this table in the same commit.

`release.yml` passes the version to the platform workflows. Other runs read it from `scripts/bump-version.py current`, so no workflow needs bumping.

---

## 6. Release Procedure (for agents)

Only release when the owner asks. Pushing a tag publishes binaries to the public; confirm before pushing any tag unless the owner's request already said to tag/release.

1. **Preflight**
   - On `main`, clean tree, up to date with `origin/main` (`git status -sb`, `git fetch`).
   - Latest CI on `main` is green: `gh run list --branch main --limit 6`. A green PR is not enough: PRs don't build installers unless they touch packaging files (§7.2), so `main` is where a packaging problem first shows.
   - Read `## [Unreleased]` in `CHANGELOG.md`; fill in anything missing from `git log v<last>..HEAD --oneline`.
2. **Choose the bump** with §3 and state the reasoning to the owner in one or two lines.
3. **Bump**: `python3 scripts/bump-version.py patch|minor|major` (or an explicit `X.Y.Z`). Add `--dry-run` first if unsure. It ends with `OK: all N version fields are X.Y.Z`.
4. **Commit** the bump on its own: `git commit -am "chore(release): vX.Y.Z"` (include the repo's commit attribution trailer), then `git push origin main`.
5. **Decide rc or direct**:
   - **Release candidate required** for MINOR/MAJOR bumps and for any release that changes packaging, workflows, sidecar bundling, signing or installer scripts.
   - **Direct stable tag allowed** for PATCH releases containing only app/core code fixes.
6. **Tag and push**, once all four workflows (Core CI, macOS, Windows, Linux) are green on `main` for the bump commit: `git tag vX.Y.Z-rc.1 && git push origin vX.Y.Z-rc.1` (or `vX.Y.Z` directly).
7. **Watch** the Release run (`gh run list --workflow release.yml --limit 1`, then `gh run watch <id> --exit-status`). If a job fails, read the logs (`gh run view <id> --log-failed`), fix on `main`, push, and tag the next candidate (`-rc.2`). Never move or reuse a tag that has already been pushed.
8. **Verify** the release: `gh release view <tag> --json assets` shows all five assets (§7), and the body has the downloads table and changelog section.
9. **Promote** an rc once the owner confirms the builds work: tag the **same commit** as the rc with `vX.Y.Z` (`git tag vX.Y.Z vX.Y.Z-rc.N^{commit}`) and push. No new bump or commit is needed.
10. **Afterwards**: update "Latest stable release" in §1, and in `IMPLEMENTATION.md` if a milestone was reached. Optionally delete superseded rc releases if the owner wants (`gh release delete vX.Y.Z-rc.N --cleanup-tag`).

### 6.1 Hotfixes

Fix on `main`, add a `Fixed` changelog entry, bump PATCH, tag directly (or via rc if packaging changed). There are no release branches; if `main` has unreleased features that must not ship, ask the owner before releasing.

### 6.2 Re-running a release

**Actions → Release → Run workflow** with an existing tag rebuilds from that tag (the tag is passed to every platform build as `ref`) and updates the existing GitHub release's assets.

---

## 7. Pipeline & Artifacts

`.github/workflows/release.yml` runs on every pushed `v*` tag:

1. **prepare**: parses the tag, marks it pre-release if it contains `-`, and fails unless `scripts/bump-version.py --check <tag>` passes.
2. **core**: calls `core-ci.yml` on the tag (doc links, `cargo fmt`, clippy and `cargo test` for `downloader-core`/`downloader-ffi` on macOS, Windows and Linux).
3. **macos / windows / linux**: calls `macos.yml`, `windows.yml` and `linux.yml` with the version and tag; each runs its own test suite (XCTest including the UniFFI round-trip test, xUnit, headless GTK under Xvfb + clippy) before packaging. The macOS workflow also runs an offline JavaScript smoke test with the bundled Deno after optional Developer ID signing. Failure blocks DMG creation.
4. **publish-release**: runs only if **all** of the above passed. It generates `SHA256SUMS`, writes the release body (downloads table + `CHANGELOG.md` section), and publishes with `softprops/action-gh-release`, failing if any expected file is missing.

| Asset | Built by | Notes |
|---|---|---|
| `Dabbler-X.Y.Z-x64.exe` | `windows.yml` | Inno Setup per-user installer; unsigned (Windows code signing is intentionally not used). Releases compress with `lzma2/ultra64`; other builds use `lzma2/fast` |
| `Dabbler-X.Y.Z-x64.zip` | `windows.yml` | Portable self-contained build |
| `Dabbler-X.Y.Z-arm64.dmg` | `macos.yml` | Apple Silicon only; ad-hoc signed unless signing secrets are set |
| `Dabbler-X.Y.Z-x86_64.AppImage` | `linux.yml` | Bundles all sidecars |
| `SHA256SUMS` | `release.yml` | `sha256sum` of the four files above |

Release candidates carry the suffix in file names too (`Dabbler-0.2.0-rc.1-x64.exe`).

> **The in-app updater depends on these names.** Shipped apps read `/releases/latest` and download `Dabbler-X.Y.Z-arm64.dmg`, `Dabbler-X.Y.Z-x64.exe` or `Dabbler-X.Y.Z-x86_64.AppImage`, then verify it against `SHA256SUMS` ([APP_UPDATES.md](APP_UPDATES.md)). Renaming an asset, dropping `SHA256SUMS`, or changing the DMG to hold anything other than `Dabbler.app` breaks updates for every installed copy. A tag only reaches users through the updater once it is published as a **stable** (non-pre-release) release, so release candidates never auto-update anyone. Inno Setup's `AppId` must never change, because silent upgrades rely on it.

Adding a platform or architecture: add the build to the platform workflow, follow the naming pattern `Dabbler-<version>-<arch>.<ext>`, add a row to the downloads table in `release.yml`, this table, and the README, and treat it as a MINOR bump.

### 7.1 Rust toolchain and CI caches

- `rust-toolchain.toml` pins an exact Rust version, and every workflow installs it with `rustup toolchain install`. Cargo caches are keyed on the compiler, so a floating `stable` empties all of them on each Rust release (about 33 extra job-minutes on 2026-12-24).
- To upgrade Rust, change `channel` in its own commit. The first run on `main` rebuilds the caches.
- Only `main` saves Cargo caches (`save-if`). PRs and tags restore them. A PR that changes `Cargo.lock` or the toolchain recompiles the affected crates on each push until it merges.
- Runs on `main` are never cancelled part-way, because `rust-cache` saves only when the job succeeds. On 2026-12-25, cancelled and failed `main` runs left Windows without a current cache, and the next four PR jobs each spent about 2.5 minutes on Rust instead of about 20 seconds. Don't use `cache-on-failure` to work around this: it can store a half-built cache that is then never replaced.
- macOS caches the built `uniffi-bindgen` per UniFFI version, and Windows caches `uniffi-bindgen-cs`.
- Linux caches its `apt` packages per runner image version and installs them without the network. If that fails, the job installs from the Ubuntu mirror as before.

### 7.2 What pull requests build

PRs compile all three apps and run every test, but don't build the DMG, ZIP, installer or AppImage. Each platform workflow has a **Decide whether to package** step that packages when:

- the run is not for a PR (`main`, release tags and manual runs), or
- the PR changes that platform's packaging files, `scripts/fetch-sidecars.py` or the workflow itself. The step lists the exact paths. Add new packaging files there.

On PRs that don't package, Windows and Linux also skip the sidecar download, and macOS skips the Release-configuration build and the bundled Deno check. A packaging problem caused by any other file therefore first shows on `main`, so check that `main` is green before tagging (§6).

---

## 8. Not Yet in Place

Windows Authenticode signing is **not planned** (owner decision, 2026-12-17); don't add it unless asked. Linux ships as an AppImage only (owner decision, 2026-12-25); don't add Flatpak, `.deb` or `.rpm`. Tracked so agents don't assume they exist: Developer ID signing/notarization (secrets not configured), Sparkle appcast, Homebrew Cask, winget manifest, Linux `aarch64` and Windows `arm64` release builds. (In-app update checks and one-click installs shipped; see [APP_UPDATES.md](APP_UPDATES.md).)
