# macOS Platform Architecture & Structure

- **Status**: Active
- **Last Updated**: 2026-12-13
- **Scope**: `apps/macos/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md), [UI_UX_SPEC.md](../specs/UI_UX_SPEC.md), [COOKIES_AND_AUTH.md](../specs/COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](../specs/SIDECAR_BINARIES.md)

---

## 1. Platform Overview & Requirements

- **UI Framework**: **SwiftUI** (with minimal **AppKit** bridges for folder pickers, Reveal in Finder, Dock tile progress, and lifecycle hooks).
- **Minimum OS**: **macOS 14.0 (Sonoma)** (enables native `@Observable`, modern `Settings` scene, `ContentUnavailableView`, and Swift concurrency ergonomics).
- **Architectures**: Universal binary (`arm64` Apple Silicon + `x86_64` Intel).
- **Core Bridge**: Local Swift Package `DownloaderCore` wrapping `DownloaderCoreFFI.xcframework` + UniFFI-generated Swift sources from `crates/downloader-ffi`.
- **Distribution Model**: **Direct Distribution (Non-Sandboxed, Developer ID Signed & Notarized)** via `.dmg` and Homebrew Cask.
  - *Why not Mac App Store / App Sandbox?* App Sandbox strictly forbids spawning user-updated `yt-dlp` binaries and reading browser cookie databases (`~/Library/Application Support/Firefox/Profiles`, Chrome, Safari).

---

## 2. Project Directory Structure (`apps/macos/`)

```text
apps/macos/
├── project.yml                              # XcodeGen spec (generates UniversalDownloader.xcodeproj cleanly)
├── UniversalDownloader.xcodeproj/           # Generated via `xcodegen generate` (gitignored)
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
│   │   ├── UniversalDownloaderApp.swift     # @main App, WindowGroup, Settings scene, Cmd shortcuts
│   │   ├── AppDelegate.swift                # NSApplicationDelegate: graceful client.shutdown() on quit, Dock tile
│   │   └── AppCommands.swift                # Native macOS menu bar items (File, Download, View, Help)
│   ├── State/
│   │   ├── DownloaderClientProtocol.swift   # Protocol alias & helpers enabling mock-injected XCTests
│   │   ├── DownloaderStore.swift            # @MainActor @Observable view model owning DownloaderClient
│   │   └── CoreEventBridge.swift            # Implements DownloaderEventListener -> hops to @MainActor
│   ├── Views/
│   │   ├── ContentView.swift                # Main window layout & responsive column
│   │   ├── HeaderStatusView.swift           # Toolbar status chip, theme switcher, settings trigger
│   │   ├── HeroDownloadCard.swift           # YouTube/Instagram segmented switcher, URL field, options, footer
│   │   ├── AdvancedCookiesSection.swift     # Collapsible browser picker & cookies.txt selector
│   │   ├── ActiveStatusCard.swift           # Large tabular-nums %, progress bar, ETA/speed, error hint, Cancel
│   │   ├── QueueHistorySection.swift        # Active queue + recent history rows with Reveal in Finder / Retry
│   │   ├── ActivityLogDisclosure.swift      # Collapsible monospace dark log viewer + Copy Log
│   │   └── Settings/
│   │       ├── SettingsView.swift           # TabView (General + Tools) inside native macOS Settings window
│   │       ├── GeneralSettingsTab.swift     # Output dir, theme, defaults, concurrency
│   │       └── ToolsSettingsTab.swift       # yt-dlp / ffmpeg / deno versions + Update yt-dlp button
│   ├── Platform/
│   │   ├── FolderPicker.swift               # NSOpenPanel wrapper for directory & cookies.txt selection
│   │   ├── FinderBridge.swift               # NSWorkspace.shared.activateFileViewerSelecting([url])
│   │   ├── DockProgressController.swift     # NSDockTile custom progress indicator + completion badge
│   │   ├── NotificationService.swift        # UNUserNotificationCenter for background download completion
│   │   └── PrivacySettingsLinks.swift       # Deep link to Full Disk Access for Safari cookie hint
│   └── Resources/
│       ├── Assets.xcassets/                 # AppIcon (16..1024px), AccentColor, custom brand glyph
│       ├── Info.plist                       # Bundle ID, LSMinimumSystemVersion (14.0), Sparkle keys
│       ├── Entitlements.plist               # Hardened runtime flags (non-sandboxed!)
│       └── bin/                             # Bundled signed sidecars (gitignored; populated by fetch-sidecars.py)
│           ├── yt-dlp
│           ├── ffmpeg
│           ├── ffprobe
│           └── deno
└── Tests/
    └── UniversalDownloaderTests/
        ├── DownloaderStoreTests.swift       # Mocked client state transitions, tab auto-switch, form validation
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

### 3.2 Bundled Sidecars Lookup
On startup, `DownloaderStore` passes:
```swift
let bundledBinDir = Bundle.main.resourceURL?.appendingPathComponent("bin").path
```
to `DownloaderClient(bundledBinDir: bundledBinDir, listener: bridge)`.

### 3.3 Clean Shutdown
`AppDelegate.applicationWillTerminate(_:)` calls `store.shutdown()` synchronously before macOS terminates the process so `downloader-core` sends `SIGTERM`/`SIGKILL` to active `yt-dlp`/`ffmpeg` process groups and removes staging directories.

---

## 4. Native macOS Integrations & HIG

- **Window Chrome**: Unified toolbar style (`.windowToolbarStyle(.unified)`), subtle translucent background material where appropriate, native macOS `Settings` window (`Cmd+,`), and standard macOS menu bar commands (`Cmd+L` focus URL, `Cmd+1`/`Cmd+2` switch source, `Cmd+O` choose folder, `Cmd+.` cancel).
- **Theme Support**: Maps `ThemePreference` (`System`, `Light`, `Dark`) directly to `NSApp.appearance` (`nil`, `.aqua`, `.darkAqua`) and clears any per-window `window.appearance` overrides (re-applied on `applicationDidFinishLaunching` and window appear). Avoids SwiftUI's `.preferredColorScheme(_:)` on macOS windows, which gets stuck on `.light`/`.dark` when reverted back to `nil` (`System`).
- **Reveal in Finder**: Calls `NSWorkspace.shared.activateFileViewerSelecting([fileURL])`, highlighting the exact saved `.mp4`/`.mp3` file in Finder (falling back to `NSWorkspace.shared.open(outputDirURL)` if moved).
- **Dock Progress**: Updates `NSApp.dockTile` with a native thin progress bar during active downloads and bounces gently (`NSApp.requestUserAttention(.informationalRequest)`) when a download finishes while the app is unfocused.
- **Notifications**: Optional macOS Notification Center alerts on download completion/failure when window is not key.
- **Drag & Drop / Clipboard**: Supports dropping a YouTube/Instagram URL onto the window or Dock icon, plus a one-click Paste button next to the URL field.

---

## 5. Signing, Entitlements & Notarization

### 5.1 Entitlements (`Entitlements.plist` & `YtDlpEntitlements.plist`)
- Main app (`Entitlements.plist`): `com.apple.security.app-sandbox`: **`false`** (required for browser cookies & updated sidecar execution); Hardened Runtime enabled (`--options runtime`).
- Bundled `yt-dlp` (`YtDlpEntitlements.plist`): `com.apple.security.cs.disable-library-validation`: **`true`** and `com.apple.security.cs.allow-unsigned-executable-memory`: **`true`** — required because official `yt-dlp_macos` is a PyInstaller single-file binary that extracts and `dlopen`s its embedded `Python.framework` under Hardened Runtime.

### 5.2 Signing Order (Critical for Notarization)
Sign inside-out before creating the `.dmg`:
1. Sign every sidecar binary in `Contents/Resources/bin/` (`yt-dlp` with `--entitlements Sources/Resources/YtDlpEntitlements.plist`, plus `ffmpeg`, `ffprobe`, `deno`) with `--force --options runtime --timestamp --sign "Developer ID Application: ..."`.
2. Sign embedded frameworks (e.g., `Sparkle.framework` if enabled).
3. Sign the outer `Universal Downloader.app` bundle.
4. Package into a stylized `.dmg` (`create-dmg` / `hdiutil`) and sign the `.dmg`.
5. Submit via `xcrun notarytool submit ... --wait` and run `xcrun stapler staple`.

### 5.3 App Updates & Packaging
- **Primary Distribution**: Universal notarized `.dmg` attached to GitHub Releases.
- **Homebrew Cask**: `universal-downloader.rb` formula pointing to GitHub Release `.dmg` + SHA-256.
- **In-App App Updates**: **Sparkle 2** (`appcast.xml` hosted on GitHub Releases) for main app UI/core updates — separate from `downloader-core`'s independent `yt-dlp` self-updater.

---

## 6. Build, Install & Development Commands

```bash
# Quick one-step Release build & local install into /Applications/Snatch.app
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
xcodebuild -project Snatch.xcodeproj -scheme Snatch -configuration Debug test
```
