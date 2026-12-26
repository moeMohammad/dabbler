# macOS Platform Architecture & Structure

- **Status**: Active
- **Last Updated**: 2026-12-26
- **Scope**: `apps/macos/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md), [UI_UX_SPEC.md](../specs/UI_UX_SPEC.md), [COOKIES_AND_AUTH.md](../specs/COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](../specs/SIDECAR_BINARIES.md), [APP_UPDATES.md](../specs/APP_UPDATES.md)

---

## 1. Platform Overview & Requirements

- **UI Framework**: **SwiftUI** (with minimal **AppKit** bridges for folder pickers, Reveal in Finder, Dock tile progress, and lifecycle hooks).
- **Minimum OS**: **macOS 14.0 (Sonoma)** (enables native `@Observable`, modern `Settings` scene, `ContentUnavailableView`, and Swift concurrency ergonomics).
- **Architectures**: Release builds are **Apple Silicon (`arm64`) only**. `scripts/gen-swift-bindings.sh` / `install-macos.sh` still produce a universal local build when both `aarch64-apple-darwin` and `x86_64-apple-darwin` Rust targets are installed, but CI no longer ships an Intel binary.
- **Core Bridge**: Local Swift Package `DownloaderCore` wrapping `DownloaderCoreFFI.xcframework` + UniFFI-generated Swift sources from `crates/downloader-ffi`.
- **Distribution Model**: **Direct Distribution (Non-Sandboxed)** via `.dmg` and Homebrew Cask. Target is Developer ID signed & notarized; **current release builds are ad-hoc signed only** (no Developer ID certificate is configured), so users must approve the first launch via *System Settings → Privacy & Security → Open Anyway* or `xattr -dr com.apple.quarantine` (documented in `README.md`).
  - *Why not Mac App Store / App Sandbox?* App Sandbox strictly forbids spawning user-updated `yt-dlp` binaries and reading browser cookie databases (`~/Library/Application Support/Firefox/Profiles`, Chrome, Safari).

---

## 2. Project Directory Structure (`apps/macos/`)

```text
apps/macos/
├── project.yml                              # XcodeGen spec (generates Dabbler.xcodeproj cleanly)
├── Dabbler.xcodeproj/                       # Generated via `xcodegen generate` (gitignored)
├── Packages/
│   └── DownloaderCore/                      # Local SwiftPM package wrapping UniFFI output
│       ├── Package.swift                    # Declares binaryTarget(DownloaderCoreFFI) + target(DownloaderCore)
│       ├── Binaries/
│       │   └── DownloaderCoreFFI.xcframework/  # Built by scripts/gen-swift-bindings.sh (gitignored)
│       └── Sources/
│           └── DownloaderCore/
│               └── DownloaderCore.swift     # Generated UniFFI Swift bindings (per uniffi.toml module_name)
├── Sources/
│   ├── App/
│   │   ├── UniversalDownloaderApp.swift     # @main App, WindowGroup (700×600, min 540×560), Settings scene, Cmd shortcuts; starts automatic app-update checks on first window appear
│   │   ├── AppDelegate.swift                # NSApplicationDelegate: graceful client.shutdown() on quit, Dock tile
│   │   └── AppCommands.swift                # Native macOS menu bar items (App menu "Check for Updates…" after About, File, Download, View incl. ⌘⇧D Downloads Sidebar & ⌘⇧L Log, Help)
│   ├── State/
│   │   ├── DownloaderClientProtocol.swift   # Protocol alias + quiet presentation models (QueueFilter, TerminalLineKind, AppUpdateState banner/status copy)
│   │   ├── DownloaderStore.swift            # @MainActor @Observable view model owning DownloaderClient + toggleable sidebar, Firefox retry & app self-update state/actions
│   │   └── CoreEventBridge.swift            # Implements DownloaderEventListener -> hops to @MainActor
│   ├── Views/
│   │   ├── StudioTheme.swift                # Minimal flat WCAG AA Light/Dark tokens (zero gradients/glows), matte CTA, quiet styles, shared segmented track & error banner, SourceIconView vector glyphs
│   │   ├── ContentView.swift                # Focused Quiet Workbench with toggleable right Downloads sidebar (inline >= 820 / overlay < 820), native titlebar & drag-and-drop
│   │   ├── UpdateBannerView.swift           # App self-update banner above the hero card (Available / Downloading / Ready / Installing / Failed)
│   │   ├── HeaderStatusView.swift           # Logo-free trailing toolbar: conditional Updating/Tools Issue status, Theme, Settings & Downloads Sidebar toggle (sidebar.right)
│   │   ├── HeroDownloadCard.swift           # Open-surface Capture Area: neutral segmented source/format/resolution, 44pt URL field, Firefox checkbox, matte CTA
│   │   ├── AdvancedCookiesSection.swift     # Inline hairline-indented browser picker & cookies.txt selector with Safari FDA deep link & strict mutual exclusivity
│   │   ├── ActiveStatusCard.swift           # Minimal Transfer Status: quiet idle line; active 30pt tabular %, flat 4pt bar, plain meta line, 1-click error recovery
│   │   ├── QueueHistorySection.swift        # Toggleable Right Downloads Sidebar (300–350pt): All · Active · History underline tabs, airy hairline rows, 2pt active progress
│   │   ├── ActivityLogDisclosure.swift      # Quiet bottom hairline disclosure + flat monospace pane with restrained error/warning tinting
│   │   └── Settings/
│   │       ├── SettingsView.swift           # TabView (General + Tools) inside native macOS Settings window
│   │       ├── GeneralSettingsTab.swift     # Output dir, Appearance segmented picker, download defaults, concurrency
│   │       └── ToolsSettingsTab.swift       # Quiet summary row, sidecar version/path rows, App Updates group (auto-check toggle, Version, Check for Updates), Check for yt-dlp Updates
│   ├── Platform/
│   │   ├── FolderPicker.swift               # NSOpenPanel wrapper for directory & cookies.txt selection
│   │   ├── FinderBridge.swift               # NSWorkspace.shared.activateFileViewerSelecting([url])
│   │   ├── DockProgressController.swift     # NSDockTile custom progress indicator + completion badge
│   │   ├── NotificationService.swift        # UNUserNotificationCenter for background download completion
│   │   └── PrivacySettingsLinks.swift       # Deep link to Full Disk Access for Safari cookie hint
│   └── Resources/
│       ├── Assets.xcassets/                 # AppIcon (16..1024px), AccentColor
│       ├── Info.plist                       # Bundle ID, LSMinimumSystemVersion (14.0)
│       ├── Entitlements.plist               # Hardened runtime flags (non-sandboxed!)
│       ├── DenoEntitlements.plist           # V8 JIT permission for Deno only
│       ├── YtDlpEntitlements.plist          # Hardened runtime entitlements for PyInstaller yt-dlp sidecar
│       └── bin/                             # Bundled signed sidecars (gitignored; populated by fetch-sidecars.py)
│           ├── yt-dlp
│           ├── ffmpeg
│           ├── ffprobe
│           └── deno
└── Tests/
    └── UniversalDownloaderTests/
        ├── DownloaderStoreTests.swift       # Mocked client state transitions, tab auto-switch, QueueFilter, Firefox cookie recovery, log classification
        ├── AppUpdateStoreTests.swift        # App self-update banner visibility, session dismiss, skip, install/relaunch, menu-check alerts
        ├── ActivityLogScrollTests.swift     # The log opens at its last line
        ├── MainColumnCenteringTests.swift   # The capture column stays centered at every width, with the sidebar open or closed and short or long folder paths
        ├── StudioPaletteContrastTests.swift # WCAG AA contrast of small text on every surface
        └── AdvancedCookiesStateTests.swift  # Mutual-exclusivity UI bindings
```

---

## 3. Core Integration & Threading (`State/`)

### 3.1 `CoreEventBridge`
Implements the UniFFI `DownloaderEventListener` protocol:
```swift
final class CoreEventBridge: DownloaderEventListener, @unchecked Sendable {
    private weak var store: DownloaderStore?

    func onEvent(event: DownloaderEvent) {
        Task { @MainActor [weak store] in
            store?.handle(event)
        }
    }
}
```
- Never performs heavy work or synchronous locks on the Rust callback thread.
- `DownloaderStore` is `@MainActor @Observable`, ensuring every SwiftUI view updates seamlessly on the main run loop.

### Playlist snapshots

The Swift binding receives each entry’s title, index, count and per-entry percent through the existing `JobUpdated` event. Rust combines split streams. `JobSnapshot.displayPercent` scales this value for a known playlist and feeds the status card, Downloads sidebar and Dock, including the interval between items. See [transfer status](../specs/UI_UX_SPEC.md#33-minimal-transfer-status-section-middle-of-left-main-pane). The committed file list and history title keep their existing semantics.

### Firefox cookie recovery

When Firefox is unavailable, display the core’s explanation once. The header and Downloads row label the retry with the selected source. Keeping Firefox selected retries the original job and repeats the metadata check. Switching sources creates a new request for the same URL, format and output folder. **Retry Without Cookies** clears the current form’s cookie selection and submits that job anonymously. The saved default remains unchanged. **Open Privacy Settings** opens the existing macOS privacy pane on an access denial. No permissions are changed by the app.

### 3.2 Bundled Sidecars Lookup
On startup, `DownloaderStore` passes:
```swift
let bundledBinDir = Bundle.main.resourceURL?.appendingPathComponent("bin").path
```
to `DownloaderClient(bundledBinDir: bundledBinDir, listener: bridge)`.

### 3.3 Clean Shutdown
`AppDelegate.applicationWillTerminate(_:)` calls `store.shutdown()` synchronously before macOS terminates the process so `downloader-core` sends `SIGTERM`/`SIGKILL` to active `yt-dlp`/`ffmpeg` process groups and removes staging directories.

### 3.4 App Self-Update
The full behavior (feed, install strategy, state machine, copy) is defined in [APP_UPDATES.md](../specs/APP_UPDATES.md). All update logic lives in `downloader-core`; the macOS app only renders state and forwards actions:
- **State**: `DownloaderStore` holds `appUpdateState` (seeded from `getAppUpdateState()`, then updated by `DownloaderEvent.appUpdateStateChanged` via `CoreEventBridge`), `currentAppVersion`, the session-dismissed version, and an inline action error. Banner/status copy lives in the `AppUpdateState` extension in `DownloaderClientProtocol.swift`.
- **Automatic checks**: `UniversalDownloaderApp` calls `store.startAutomaticAppUpdateChecks()` from the main window's `onAppear` (idempotent in the store and in the core).
- **Banner** (`UpdateBannerView`): shown above the hero card for `Available`, `Downloading`, `ReadyToInstall`, `Installing` and `Failed { info: Some }`. ✕ hides it for that version until next launch; a user-initiated check (Settings or menu) clears the dismissal. Notify-only builds (run from the DMG, translocated, or read-only folder) get **Download**, which opens `release_url`.
- **Settings**: Tools tab → **App Updates** group with the `autoCheckAppUpdates` toggle (persisted through `store.updateSettings`), **Version X**, **Check for Updates**, and a status line.
- **Menu**: App menu → **Check for Updates…** (right after About). If that check ends `UpToDate` or `Failed`, a small `NSAlert` (sheet on the key window) reports it.
- **Install & restart**: **Restart to update** runs the blocking `installAppUpdate()` in a detached task. On success `PlatformBridge.relaunchAndTerminate` opens `relaunchPath` with `NSWorkspace.openApplication` (`createsNewApplicationInstance = true`), then calls `NSApp.terminate(nil)`. `applicationWillTerminate` still runs `store.shutdown()`. `UpdateBlocked` (e.g. active downloads) is shown inline in the banner.

---

## 4. Native macOS Integrations & HIG

- **Window Chrome & Toggleable Downloads Sidebar**: Launches at `700 × 600` (minimum `540 × 560`) into a clean, centered capture pane (`maxWidth: 660`) with the right `Downloads` sidebar **collapsed by default**. Uses macOS's native `.navigationTitle("Dabbler")` under `.windowToolbarStyle(.unified)` with **no in-window logo or custom `.navigation` toolbar item** (avoiding macOS 26 Tahoe Liquid Glass capsule clipping; `AppIcon.appiconset` stays strictly for Dock/Finder). Trailing toolbar controls (`StudioToolbarContent`) host conditional tool status (hidden when `Ready`/`Checking`, shown only for `Updating…` or `Tools Issue`), Theme switcher, Settings gear, and the **`sidebar.right` Downloads Sidebar toggle** (which shows a quiet compact active count when closed and active/queued jobs exist). Toggling via the toolbar button or `Cmd+Shift+D` opens the `Downloads` sidebar (`All · Active · History` underline tabs, hairline rows) inline beside the main pane at widths `>= 820pt` (`300–350pt` wide, `1px` vertical hairline) or as a smooth dismissible trailing overlay drawer at `< 820pt` (closing on outside click, `Esc`, or `Cmd+Shift+D`). Custom monochrome `SourceIconView` vectors render authentic rounded-square Instagram and rounded-rect YouTube glyphs cleanly across tabs and sidebar rows.
- **Minimal Flat Palette & Accessibility**: Uses flat WCAG AA Light/Dark luminance stepping (`StudioTheme.swift`) with zero gradients, zero glows, one matte monochrome primary CTA (`#18181B` Light / `#F4F4F5` Dark), and one calm solid blue accent (`#2563EB` Light / `#60A5FA` Dark). Honors `@Environment(\.colorSchemeContrast)` (strengthening hairlines & control borders in High Contrast) and `@Environment(\.accessibilityReduceMotion)` (disabling slide/pulse animations). Standard macOS menu bar commands remain intact (`Cmd+L` focus URL, `Cmd+Shift+V` paste & focus, `Cmd+1`/`Cmd+2` switch source, `Cmd+O` choose folder, `Cmd+Shift+D` toggle Downloads Sidebar, `Cmd+Shift+L` toggle Activity Log, `Cmd+.` cancel, `Cmd+,` Settings).
- **Theme Support**: Maps `ThemePreference` (`System`, `Light`, `Dark`) directly to `NSApp.appearance` (`nil`, `.aqua`, `.darkAqua`) and clears any per-window `window.appearance` overrides (re-applied on `applicationDidFinishLaunching` and window appear). Avoids SwiftUI's `.preferredColorScheme(_:)` on macOS windows, which gets stuck on `.light`/`.dark` when reverted back to `nil` (`System`).
- **Reveal in Finder**: Calls `NSWorkspace.shared.activateFileViewerSelecting([fileURL])`, highlighting the exact saved `.mp4`/`.mp3` file in Finder (falling back to `NSWorkspace.shared.open(outputDirURL)` if moved, and to a toast if the folder is gone too).
- **Dock Progress**: Updates `NSApp.dockTile` with a native thin progress bar during active downloads (redrawn only when the bar moves by at least 0.5% or changes mode) and bounces gently (`NSApp.requestUserAttention(.informationalRequest)`) when a download finishes while the app is unfocused.
- **Notifications**: Optional macOS Notification Center alerts on download completion/failure when the app is not active. The first alert asks for permission and is delivered once the user allows it.
- **Drag & Drop / Clipboard**: Supports dropping a YouTube/Instagram URL onto the window (highlighting the window and URL input cleanly in the calm accent), plus a quiet borderless `Paste` action inside the URL field.

---

## 5. Signing, Entitlements & Notarization

### 5.1 Entitlements
- Main app (`Entitlements.plist`): `com.apple.security.app-sandbox`: **`false`** (required for browser cookies & updated sidecar execution); Hardened Runtime enabled (`--options runtime`).
- Bundled `yt-dlp` (`YtDlpEntitlements.plist`): `com.apple.security.cs.disable-library-validation`: **`true`** and `com.apple.security.cs.allow-unsigned-executable-memory`: **`true`** — required because official `yt-dlp_macos` is a PyInstaller single-file binary that extracts and `dlopen`s its embedded `Python.framework` under Hardened Runtime.
- Bundled Deno (`DenoEntitlements.plist`) receives only [`com.apple.security.cs.allow-jit`](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-jit) when re-signed locally or with Developer ID. V8 needs this permission to reserve its code range under Hardened Runtime. The app and other tools do not inherit it.

### 5.2 Signing Order (Critical for Notarization)
Sign inside-out before creating the `.dmg`:
1. Sign every sidecar binary in `Contents/Resources/bin/` (`yt-dlp` with `--entitlements Sources/Resources/YtDlpEntitlements.plist`, Deno with `--entitlements Sources/Resources/DenoEntitlements.plist`, plus `ffmpeg` and `ffprobe` without entitlements) with `--force --options runtime --timestamp --sign "Developer ID Application: ..."`.
2. Sign any embedded frameworks (none today).
3. Sign the outer `Dabbler.app` bundle.
4. Package into a stylized `.dmg` (`create-dmg` / `hdiutil`) and sign the `.dmg`.
5. Submit via `xcrun notarytool submit ... --wait` and run `xcrun stapler staple`.

The local installer runs `scripts/check-macos-deno.sh` after signing the sidecars and before replacing the installed app. The local manifest records post-sign sizes and versions for yt-dlp, Deno, ffmpeg and ffprobe. CI runs the same offline JavaScript test before creating the DMG, including when Developer ID signing is skipped. A successful `deno --version` alone does not exercise V8.

### 5.3 App Updates & Packaging
- **CI**: PRs run the tests but only build the DMG when they change packaging files ([RELEASES_AND_VERSIONING.md §7.2](../specs/RELEASES_AND_VERSIONING.md#72-what-pull-requests-build)).
- **Primary Distribution**: Apple Silicon `Dabbler-<version>-arm64.dmg` attached to GitHub Releases (built on the arm64 `macos-15` runner with `ARCHS=arm64` and arm64-only sidecars from `fetch-sidecars.py --arch arm64`). `.github/workflows/macos.yml` performs Developer ID signing & notarization only when the `MACOS_SIGNING_*` / `APPLE_*` secrets are configured; until then the `.dmg` ships ad-hoc signed and un-notarized.
- **Homebrew Cask**: `universal-downloader.rb` formula pointing to GitHub Release `.dmg` + SHA-256.
- **In-App App Updates**: Built into `downloader-core` (no Sparkle): it checks GitHub Releases, downloads `Dabbler-X.Y.Z-arm64.dmg`, verifies it against `SHA256SUMS`, swaps the `.app` bundle in place and relaunches (see §3.4 and [APP_UPDATES.md](../specs/APP_UPDATES.md)). This is separate from the core's `yt-dlp` self-updater.

---

## 6. Build, Install & Development Commands

```bash
# Quick one-step Release build & local install into /Applications/Dabbler.app
# (fetches sidecars if missing, rebuilds XCFramework + Swift bindings, runs xcodegen + Release build, installs & verifies):
./scripts/install-macos.sh

# Or step-by-step for Debug development & XCTests:
# 1. Fetch macOS sidecar binaries (yt-dlp, ffmpeg, ffprobe, deno) into apps/macos/Sources/Resources/bin
python3 scripts/fetch-sidecars.py --platform macos

# 2. Build Rust universal XCFramework + regenerate Swift UniFFI bindings
./scripts/gen-swift-bindings.sh

# 3. Generate Xcode project (if using XcodeGen) and build/test
cd apps/macos
xcodegen generate
# Also runs the UniFFI round-trip test from Packages/DownloaderCore
xcodebuild -project Dabbler.xcodeproj -scheme Dabbler -configuration Debug test
```
