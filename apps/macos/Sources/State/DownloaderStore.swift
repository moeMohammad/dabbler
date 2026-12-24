import AppKit
import DownloaderCore
import Foundation
import Observation
import SwiftUI

/// Abstraction over macOS AppKit / OS side effects so `DownloaderStore` stays 100% unit-testable.
@MainActor
protocol PlatformBridge: AnyObject {
    func pickOutputDirectory(initialPath: String?) -> String?
    func pickCookieFile(initialPath: String?) -> String?
    func revealInFinder(paths: [String], fallbackDirectory: String)
    func openFullDiskAccessSettings()
    func updateDockProgress(percent: Double?, isActive: Bool)
    func notifyDockCompletion()
    func resetDockProgress()
    func postCompletionNotification(title: String, outputSummary: String)
    func postFailureNotification(title: String, reason: String)
    func readClipboardString() -> String?
    func copyToClipboard(_ text: String)
    func applyAppearance(_ theme: ThemePreference)
    func announceAccessibility(_ message: String)
    func openExternalURL(_ url: URL)
    func presentInfoAlert(title: String, message: String)
    /// Launches `relaunchPath` as a new instance (when set), then terminates this app.
    func relaunchAndTerminate(relaunchPath: String?)
}

@MainActor
final class LivePlatformBridge: PlatformBridge {
    private let dockProgress = DockProgressController()
    private let notifications = NotificationService()
    private let isRunningUnderTests = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil

    func pickOutputDirectory(initialPath: String?) -> String? {
        FolderPicker.pickOutputDirectory(initialPath: initialPath)
    }

    func pickCookieFile(initialPath: String?) -> String? {
        FolderPicker.pickCookieFile(initialPath: initialPath)
    }

    func revealInFinder(paths: [String], fallbackDirectory: String) {
        FinderBridge.reveal(paths: paths, fallbackDirectory: fallbackDirectory)
    }

    func openFullDiskAccessSettings() {
        PrivacySettingsLinks.openFullDiskAccess()
    }

    func updateDockProgress(percent: Double?, isActive: Bool) {
        dockProgress.update(percent: percent, isActive: isActive)
    }

    func notifyDockCompletion() {
        dockProgress.notifyCompletionBounce()
    }

    func resetDockProgress() {
        dockProgress.reset()
    }

    func postCompletionNotification(title: String, outputSummary: String) {
        notifications.postDownloadCompleted(title: title, outputSummary: outputSummary)
    }

    func postFailureNotification(title: String, reason: String) {
        notifications.postDownloadFailed(title: title, reason: reason)
    }

    func readClipboardString() -> String? {
        NSPasteboard.general.string(forType: .string)
    }

    func copyToClipboard(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    func applyAppearance(_ theme: ThemePreference) {
        guard !isRunningUnderTests, let app = NSApp else { return }
        app.appearance = theme.nsAppearance
        // Clear any per-window appearance overrides so every open window (main, Settings,
        // panels) inherits `NSApp.appearance` and reverts cleanly to the live system theme
        // when switching back to `.system` (`nil`).
        for window in app.windows where window.appearance != nil {
            window.appearance = nil
        }
    }

    func announceAccessibility(_ message: String) {
        guard !isRunningUnderTests, let app = NSApp else { return }
        NSAccessibility.post(
            element: app as Any,
            notification: .announcementRequested,
            userInfo: [
                .announcement: message,
                .priority: NSAccessibilityPriorityLevel.high.rawValue,
            ]
        )
    }

    func openExternalURL(_ url: URL) {
        NSWorkspace.shared.open(url)
    }

    func presentInfoAlert(title: String, message: String) {
        guard !isRunningUnderTests else { return }
        let alert = NSAlert()
        alert.alertStyle = .informational
        alert.messageText = title
        alert.informativeText = message
        alert.addButton(withTitle: "OK")
        // Prefer a non-blocking sheet so Core events keep flowing to the main actor.
        if let window = NSApp?.keyWindow ?? NSApp?.mainWindow {
            alert.beginSheetModal(for: window, completionHandler: nil)
        } else {
            alert.runModal()
        }
    }

    func relaunchAndTerminate(relaunchPath: String?) {
        guard let relaunchPath, !relaunchPath.isEmpty else {
            NSApp?.terminate(nil)
            return
        }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.createsNewApplicationInstance = true
        configuration.activates = true
        NSWorkspace.shared.openApplication(
            at: URL(fileURLWithPath: relaunchPath),
            configuration: configuration
        ) { @Sendable _, _ in
            // Terminate even if the relaunch failed: the bundle on disk was already replaced,
            // so continuing to run the old in-memory build is worse than asking for a manual launch.
            // `applicationWillTerminate` still runs `store.shutdown()` -> `client.shutdown()`.
            Task { @MainActor in
                NSApp?.terminate(nil)
            }
        }
    }
}

enum SettingsTab: String, Hashable, Sendable {
    case general
    case tools
}

@MainActor
@Observable
final class DownloaderStore {
    private static let maxLogLines = 2_000
    private static let historyFetchLimit: UInt32 = 100

    private let client: CoreDownloaderClient
    private let platform: PlatformBridge
    private let eventBridge: CoreEventBridge?

    private var previousJobStates: [String: JobState] = [:]
    private var featuredJobId: String?
    private var toastDismissTask: Task<Void, Never>?
    private var hasShutDown = false
    private var hasStartedAutomaticAppUpdateChecks = false
    /// Set by the app menu's "Check for Updates…" so an `UpToDate` / `Failed` result gets an alert.
    private var isAwaitingMenuUpdateCheckResult = false

    // MARK: - Core-backed State

    var settings: AppSettingsDto
    var sidecarStatus: SidecarStatusDto
    var supportedBrowsers: [BrowserInfo]
    var jobs: [JobSnapshot]
    var history: [HistoryEntryDto]

    // MARK: - App Self-Update State (docs/specs/APP_UPDATES.md)

    var appUpdateState: AppUpdateState
    let currentAppVersion: String
    /// Version whose banner the user closed with ✕; hidden until next launch (or a manual check).
    private(set) var dismissedAppUpdateVersion: String?
    /// Inline banner error from a refused action (e.g. `UpdateBlocked` while downloads are active).
    private(set) var appUpdateActionError: String?
    /// True while the blocking `installAppUpdate()` call runs off the main actor.
    private(set) var isInstallingAppUpdate = false

    // MARK: - Form State

    var selectedTarget: DownloadTarget = .youTube
    var urlInput: String = ""
    var youtubeMode: YouTubeMode
    var youtubeResolution: VideoResolution
    var outputDirInput: String

    // Mutually exclusive cookie selection state
    var useFirefoxCookies: Bool
    var advancedCookieMode: AdvancedCookieMode = .none
    var selectedAlternateBrowser: BrowserKind?
    var cookieFilePath: String = ""
    var isAdvancedCookiesExpanded: Bool = false

    // MARK: - UI & Feedback State

    var inlineError: String?
    var settingsError: String?
    var toastMessage: String?
    var isActivityLogExpanded: Bool = false
    var isDownloadsSidebarOpen: Bool = false
    var selectedQueueFilter: QueueFilter = .all
    var urlFocusTrigger: Int = 0
    var selectedSettingsTab: SettingsTab = .general
    var startupError: String?

    // MARK: - Initialization

    init(
        client: CoreDownloaderClient,
        platform: PlatformBridge = LivePlatformBridge(),
        eventBridge: CoreEventBridge? = nil,
        startupError: String? = nil
    ) {
        self.client = client
        self.platform = platform
        self.eventBridge = eventBridge
        self.startupError = startupError

        let loadedSettings = client.getSettings()
        let loadedBrowsers = client.supportedBrowsers()
        let loadedSidecars = client.getSidecarStatus()
        let loadedJobs = client.listJobs()
        let loadedHistory = (try? client.listHistory(limit: Self.historyFetchLimit)) ?? []
        self.appUpdateState = client.getAppUpdateState()
        self.currentAppVersion = client.currentAppVersion()

        self.settings = loadedSettings
        self.supportedBrowsers = loadedBrowsers
        self.sidecarStatus = loadedSidecars
        self.jobs = loadedJobs
        self.history = loadedHistory

        self.youtubeMode = loadedSettings.defaultYoutubeMode
        self.youtubeResolution = loadedSettings.defaultYoutubeResolution
        self.outputDirInput = loadedSettings.outputDir
        self.useFirefoxCookies = loadedSettings.defaultUseFirefoxCookies

        let nonFirefoxBrowsers = loadedBrowsers.filter { $0.kind != .firefox }
        self.selectedAlternateBrowser = nonFirefoxBrowsers.first(where: \.detected)?.kind
            ?? nonFirefoxBrowsers.first?.kind

        for job in loadedJobs {
            self.previousJobStates[job.id] = job.state
        }
        self.featuredJobId = loadedJobs.first(where: { $0.state.isActive })?.id ?? loadedJobs.last?.id

        eventBridge?.attach(store: self)
        platform.applyAppearance(loadedSettings.theme)
    }

    static func makeLive(platform: PlatformBridge = LivePlatformBridge()) -> DownloaderStore {
        let bridge = CoreEventBridge()
        let bundledBinDir = Bundle.main.resourceURL?.appendingPathComponent("bin").path
        do {
            let client = try DownloaderClient(bundledBinDir: bundledBinDir, listener: bridge)
            return DownloaderStore(client: client, platform: platform, eventBridge: bridge)
        } catch let error as FfiError {
            return DownloaderStore(
                client: FallbackOfflineClient(errorMessage: error.userMessage),
                platform: platform,
                eventBridge: nil,
                startupError: error.userMessage
            )
        } catch {
            return DownloaderStore(
                client: FallbackOfflineClient(errorMessage: error.localizedDescription),
                platform: platform,
                eventBridge: nil,
                startupError: error.localizedDescription
            )
        }
    }

    /// Lightweight store used solely when Xcode launches the app bundle as a unit-test host.
    static func makeTestHostPlaceholder() -> DownloaderStore {
        DownloaderStore(
            client: FallbackOfflineClient(errorMessage: "Test host placeholder"),
            platform: NoOpPlatformBridge(),
            eventBridge: nil
        )
    }

    // MARK: - Computed Properties

    var preferredColorScheme: ColorScheme? {
        settings.theme.colorScheme
    }

    var alternateBrowsers: [BrowserInfo] {
        supportedBrowsers.filter { $0.kind != .firefox }
    }

    var isResolutionVisible: Bool {
        selectedTarget == .youTube && youtubeMode == .video
    }

    var activeJob: JobSnapshot? {
        jobs.first { $0.state.isActive }
    }

    var hasRunningJob: Bool {
        activeJob != nil
    }

    var primaryButtonTitle: String {
        if hasRunningJob {
            return "Add to Queue"
        }
        if selectedTarget == .youTube && youtubeMode == .audioMp3 {
            return "Download MP3"
        }
        return "Download"
    }

    var statusCardJob: JobSnapshot? {
        if let active = activeJob {
            return active
        }
        if let queued = jobs.first(where: { $0.state == .queued }) {
            return queued
        }
        if let featuredJobId, let featured = jobs.first(where: { $0.id == featuredJobId }) {
            return featured
        }
        return jobs.last
    }

    var activityLogs: [String] {
        statusCardJob?.logs ?? []
    }

    var effectiveCookieConfig: CookieConfig {
        if useFirefoxCookies {
            return .firefoxDefault
        }
        switch advancedCookieMode {
        case .none:
            return .none
        case .otherBrowser:
            if let browser = selectedAlternateBrowser {
                return .browser(browser: browser)
            }
            return .none
        case .cookieFile:
            let trimmed = cookieFilePath.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { return .none }
            return .cookieFile(path: trimmed)
        }
    }

    var recentHistoryEntries: [HistoryEntryDto] {
        let activeOrSessionIds = Set(jobs.map(\.id))
        return history.filter { !activeOrSessionIds.contains($0.id) }
    }

    var activeAndQueuedJobs: [JobSnapshot] {
        jobs.filter { $0.state.isActive } + jobs.filter { $0.state == .queued }
    }

    var finishedSessionJobs: [JobSnapshot] {
        Array(jobs.filter { $0.state.isTerminal }.reversed())
    }

    var activeAndQueuedCount: Int {
        activeAndQueuedJobs.count
    }

    var activeQueueCount: Int {
        activeAndQueuedCount
    }

    var showClosedSidebarActiveBadge: Bool {
        !isDownloadsSidebarOpen && activeAndQueuedCount > 0
    }

    var historyQueueCount: Int {
        finishedSessionJobs.count + recentHistoryEntries.count
    }

    var totalQueueAndHistoryCount: Int {
        activeQueueCount + historyQueueCount
    }

    var filteredSessionJobs: [JobSnapshot] {
        switch selectedQueueFilter {
        case .all:
            return activeAndQueuedJobs + finishedSessionJobs
        case .active:
            return activeAndQueuedJobs
        case .history:
            return finishedSessionJobs
        }
    }

    var filteredHistoryEntries: [HistoryEntryDto] {
        switch selectedQueueFilter {
        case .all, .history:
            return recentHistoryEntries
        case .active:
            return []
        }
    }

    func count(for filter: QueueFilter) -> Int {
        switch filter {
        case .all:
            return totalQueueAndHistoryCount
        case .active:
            return activeQueueCount
        case .history:
            return historyQueueCount
        }
    }

    var activeAdvancedCookieBadge: String? {
        switch advancedCookieMode {
        case .none:
            return nil
        case .otherBrowser:
            guard let selected = selectedAlternateBrowser else { return nil }
            return alternateBrowsers.first(where: { $0.kind == selected })?.displayName
        case .cookieFile:
            let trimmed = cookieFilePath.trimmingCharacters(in: .whitespacesAndNewlines)
            return trimmed.isEmpty ? nil : URL(fileURLWithPath: trimmed).lastPathComponent
        }
    }

    /// Abbreviates the user's home directory to `~` purely for calm display in read-only labels.
    static func abbreviatedDisplayPath(_ path: String) -> String {
        let home = NSHomeDirectory()
        if path == home {
            return "~"
        }
        if path.hasPrefix(home + "/") {
            return "~" + path.dropFirst(home.count)
        }
        return path
    }

    var heroPercentText: String {
        guard let job = statusCardJob else { return "—" }
        if job.state == .completed { return "100%" }
        if let percent = job.displayPercent {
            return String(format: "%.1f%%", percent)
        }
        return job.state.isActive ? "…" : "—"
    }

    var statusPhaseLabel: String {
        guard let job = statusCardJob else { return "Ready when you are." }
        if job.firefoxCookiesUnavailable { return "Download failed" }
        // Size and speed already appear on the metadata line.
        let phase = job.state == .downloading || job.statusMessage.isEmpty
            ? job.state.quietStatusLabel : job.statusMessage
        if job.state.isActive, let item = job.itemLabel {
            return "\(item) · \(phase)"
        }
        return phase
    }

    var statusPillLabel: String {
        statusCardJob?.state.pillLabel ?? "Idle"
    }

    var statusMetaLineText: String {
        guard let job = statusCardJob else {
            return "Saving to \(settings.outputDir)"
        }

        if job.state == .downloading {
            var parts: [String] = []
            if let totalSize = job.totalSize, !totalSize.isEmpty {
                parts.append(totalSize)
            }
            if let speed = job.speed, !speed.isEmpty {
                parts.append(speed)
            }
            if let eta = job.eta, !eta.isEmpty {
                parts.append("ETA \(eta)")
            }
            if let idx = job.playlistIndex, let count = job.playlistCount, count > 1 {
                parts.append("Item \(idx) of \(count)")
            }
            if !parts.isEmpty {
                return parts.joined(separator: " · ")
            }
        }

        if job.state == .completed, !job.outputFiles.isEmpty {
            if job.outputFiles.count == 1, let fileName = job.primaryFileName {
                return "Saved \(fileName) to \(job.outputDir)"
            }
            return "Saved \(job.outputFiles.count) files to \(job.outputDir)"
        }

        return "Saving to \(job.outputDir)"
    }

    func canOfferFirefoxCookieRecovery(for job: JobSnapshot) -> Bool {
        job.state == .failed && job.isFirefoxCookieRecoverySuggested && !useFirefoxCookies
    }

    var hasFinishedJobs: Bool {
        jobs.contains { $0.state.isTerminal }
    }

    var isUpdatingYtDlp: Bool {
        sidecarStatus.health == .updating
    }

    var isToolStatusVisibleInHeader: Bool {
        sidecarStatus.health.isVisibleInHeader
    }

    /// The update state to render in the main-window banner, or `nil` when the banner is hidden
    /// (`Idle`, `Checking`, `UpToDate`, `Failed` without info, or dismissed for this version).
    var visibleAppUpdateBannerState: AppUpdateState? {
        guard appUpdateState.hasBanner, let info = appUpdateState.updateInfo else { return nil }
        if let dismissedAppUpdateVersion, dismissedAppUpdateVersion == info.latestVersion {
            return nil
        }
        return appUpdateState
    }

    var isAppUpdateBannerVisible: Bool {
        visibleAppUpdateBannerState != nil
    }

    var canCheckForAppUpdates: Bool {
        !appUpdateState.blocksNewCheck && !isInstallingAppUpdate
    }

    // MARK: - Form & Cookie Controls

    func selectTarget(_ target: DownloadTarget) {
        selectedTarget = target
        inlineError = nil
    }

    func updateURLInput(_ newValue: String) {
        urlInput = newValue
        if inlineError != nil {
            inlineError = nil
        }

        let trimmed = newValue.trimmingCharacters(in: .whitespacesAndNewlines)
        guard settings.autoDetectUrlTarget, !trimmed.isEmpty else { return }

        if let detected = client.detectTarget(url: trimmed), detected != selectedTarget {
            selectedTarget = detected
            showToast("Switched to \(detected.displayName)")
        }
    }

    func pasteURLFromClipboard(focusField: Bool = false) {
        if focusField {
            requestURLFocus()
        }
        guard let raw = platform.readClipboardString()?.trimmingCharacters(in: .whitespacesAndNewlines),
              !raw.isEmpty else {
            showToast("Clipboard is empty")
            return
        }
        updateURLInput(raw)
    }

    func handleDroppedOrOpenedURL(_ rawURL: String) {
        let trimmed = rawURL.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        updateURLInput(trimmed)
        requestURLFocus()
    }

    func clearURLInput() {
        urlInput = ""
        inlineError = nil
        requestURLFocus()
    }

    func requestURLFocus() {
        urlFocusTrigger &+= 1
    }

    func setUseFirefoxCookies(_ enabled: Bool) {
        inlineError = nil
        useFirefoxCookies = enabled
        if enabled {
            advancedCookieMode = .none
        }
    }

    func selectAdvancedCookieMode(_ mode: AdvancedCookieMode) {
        inlineError = nil
        advancedCookieMode = mode
        switch mode {
        case .none:
            break
        case .otherBrowser:
            useFirefoxCookies = false
            if selectedAlternateBrowser == nil {
                selectedAlternateBrowser = alternateBrowsers.first(where: \.detected)?.kind
                    ?? alternateBrowsers.first?.kind
            }
        case .cookieFile:
            useFirefoxCookies = false
        }
    }

    func selectAlternateBrowser(_ browser: BrowserKind?) {
        inlineError = nil
        selectedAlternateBrowser = browser
        if browser != nil {
            useFirefoxCookies = false
            advancedCookieMode = .otherBrowser
        } else if advancedCookieMode == .otherBrowser {
            advancedCookieMode = .none
        }
    }

    func setCookieFilePath(_ path: String) {
        inlineError = nil
        cookieFilePath = path
        if !path.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            useFirefoxCookies = false
            advancedCookieMode = .cookieFile
        } else if advancedCookieMode == .cookieFile {
            advancedCookieMode = .none
        }
    }

    func chooseCookieFile() {
        if let picked = platform.pickCookieFile(initialPath: cookieFilePath.isEmpty ? nil : cookieFilePath) {
            setCookieFilePath(picked)
        }
    }

    func clearCookieFile() {
        cookieFilePath = ""
        if advancedCookieMode == .cookieFile {
            advancedCookieMode = .none
        }
    }

    // MARK: - Output Folder & Downloads

    func chooseOutputFolder() {
        if let picked = platform.pickOutputDirectory(initialPath: outputDirInput) {
            commitOutputDir(picked)
        }
    }

    func commitOutputDir(_ rawPath: String) {
        inlineError = nil
        settingsError = nil
        do {
            let resolved = try client.setOutputDir(outputDir: rawPath)
            outputDirInput = resolved
            settings.outputDir = resolved
        } catch let error as FfiError {
            let message = error.userMessage
            inlineError = message
            platform.announceAccessibility(message)
        } catch {
            inlineError = error.localizedDescription
        }
    }

    private func validateCookieSelection() -> Bool {
        guard advancedCookieMode == .cookieFile, effectiveCookieConfig == .none else { return true }
        let message = "Select a Netscape cookies.txt file or switch Advanced Cookies to None."
        inlineError = message
        platform.announceAccessibility(message)
        return false
    }

    func submitDownload() {
        inlineError = nil
        guard validateCookieSelection() else { return }

        let trimmedOutDir = outputDirInput.trimmingCharacters(in: .whitespacesAndNewlines)
        let request = DownloadRequestDto(
            target: selectedTarget,
            url: urlInput,
            outputDir: trimmedOutDir.isEmpty ? nil : trimmedOutDir,
            youtubeMode: youtubeMode,
            resolution: youtubeResolution,
            cookies: effectiveCookieConfig
        )

        do {
            let snapshot = try client.enqueueDownload(request: request)
            upsertJob(snapshot)
            featuredJobId = snapshot.id
            urlInput = ""
            syncDockProgress()
        } catch let error as FfiError {
            let message = error.userMessage
            inlineError = message
            platform.announceAccessibility(message)
        } catch {
            inlineError = error.localizedDescription
            platform.announceAccessibility(error.localizedDescription)
        }
    }

    func cancelJob(_ jobId: String) {
        do {
            try client.cancelJob(jobId: jobId)
        } catch let error as FfiError {
            inlineError = error.userMessage
        } catch {
            inlineError = error.localizedDescription
        }
    }

    func cancelActiveJob() {
        if let active = activeJob {
            cancelJob(active.id)
        } else if let queued = jobs.first(where: { $0.state == .queued }) {
            cancelJob(queued.id)
        }
    }

    func retryLabel(for job: JobSnapshot) -> String {
        guard job.firefoxCookiesUnavailable else { return "Retry" }
        if advancedCookieMode == .cookieFile { return "Retry with Cookie File" }
        switch effectiveCookieConfig {
        case .none: return "Retry Without Cookies"
        case .firefoxDefault: return "Retry with Firefox"
        case .browser, .cookieFile: return "Retry with \(activeAdvancedCookieBadge ?? "Selected Cookies")"
        }
    }

    func retryJob(_ jobId: String) {
        inlineError = nil
        if let job = jobs.first(where: { $0.id == jobId }), job.firefoxCookiesUnavailable,
           effectiveCookieConfig != .firefoxDefault {
            guard validateCookieSelection() else { return }
            reenqueue(job, cookies: effectiveCookieConfig)
            return
        }
        do {
            let snapshot = try client.retryJob(jobId: jobId)
            upsertJob(snapshot)
            featuredJobId = snapshot.id
            syncDockProgress()
        } catch let error as FfiError {
            inlineError = error.userMessage
        } catch {
            inlineError = error.localizedDescription
        }
    }

    func switchToFirefoxCookiesAndRetry(job: JobSnapshot) {
        setUseFirefoxCookies(true)
        selectedTarget = job.target
        reenqueue(job, cookies: .firefoxDefault)
    }

    func retryWithoutCookies(job: JobSnapshot) {
        setUseFirefoxCookies(false)
        selectAdvancedCookieMode(.none)
        reenqueue(job, cookies: .none)
    }

    private func reenqueue(_ job: JobSnapshot, cookies: CookieConfig) {
        let inferredMode: YouTubeMode
        if job.formatSummary.localizedCaseInsensitiveContains("MP3") {
            inferredMode = .audioMp3
        } else if job.formatSummary.localizedCaseInsensitiveContains("MP4") {
            inferredMode = .video
        } else {
            inferredMode = youtubeMode
        }

        let inferredResolution: VideoResolution
        if job.formatSummary.contains("720") {
            inferredResolution = .p720
        } else if job.formatSummary.contains("480") {
            inferredResolution = .p480
        } else if job.formatSummary.contains("1080") {
            inferredResolution = .p1080
        } else {
            inferredResolution = youtubeResolution
        }

        let trimmedOutDir = job.outputDir.trimmingCharacters(in: .whitespacesAndNewlines)
        let request = DownloadRequestDto(
            target: job.target,
            url: job.url,
            outputDir: trimmedOutDir.isEmpty ? nil : trimmedOutDir,
            youtubeMode: inferredMode,
            resolution: inferredResolution,
            cookies: cookies
        )

        do {
            let snapshot = try client.enqueueDownload(request: request)
            upsertJob(snapshot)
            featuredJobId = snapshot.id
            if cookies == .firefoxDefault { showToast("Retrying with Firefox cookies") }
            if cookies == .none { showToast("Retrying without cookies") }
            syncDockProgress()
        } catch let error as FfiError {
            let message = error.userMessage
            inlineError = message
            platform.announceAccessibility(message)
        } catch {
            inlineError = error.localizedDescription
            platform.announceAccessibility(error.localizedDescription)
        }
    }

    func focusSessionJob(_ jobId: String) {
        guard jobs.contains(where: { $0.id == jobId }) else { return }
        featuredJobId = jobId
    }

    func removeJob(_ jobId: String) {
        do {
            try client.removeJob(jobId: jobId)
            jobs.removeAll { $0.id == jobId }
            previousJobStates.removeValue(forKey: jobId)
            if featuredJobId == jobId {
                featuredJobId = jobs.last?.id
            }
            syncDockProgress()
        } catch let error as FfiError {
            inlineError = error.userMessage
        } catch {
            inlineError = error.localizedDescription
        }
    }

    func clearFinishedJobs() {
        client.clearFinishedJobs()
        jobs.removeAll { $0.state.isTerminal }
        if let featuredJobId, !jobs.contains(where: { $0.id == featuredJobId }) {
            self.featuredJobId = jobs.last?.id
        }
        syncDockProgress()
    }

    // MARK: - History Actions

    func reloadHistory() {
        if let fetched = try? client.listHistory(limit: Self.historyFetchLimit) {
            history = fetched
        }
    }

    func deleteHistoryEntry(_ id: String) {
        do {
            try client.deleteHistoryEntry(id: id)
            history.removeAll { $0.id == id }
        } catch let error as FfiError {
            inlineError = error.userMessage
        } catch {
            inlineError = error.localizedDescription
        }
    }

    func clearHistory() {
        do {
            try client.clearHistory()
            history.removeAll()
        } catch let error as FfiError {
            inlineError = error.userMessage
        } catch {
            inlineError = error.localizedDescription
        }
    }

    func loadURLFromHistory(_ entry: HistoryEntryDto) {
        selectedTarget = entry.target
        urlInput = entry.url
        inlineError = nil
        requestURLFocus()
    }

    // MARK: - Settings & Tools

    func cycleTheme() {
        var updated = settings
        updated.theme = settings.theme.next
        updateSettings(updated)
    }

    func reapplyAppearance() {
        platform.applyAppearance(settings.theme)
    }

    func updateSettings(_ updated: AppSettingsDto) {
        settingsError = nil
        do {
            let persisted = try client.updateSettings(settings: updated)
            settings = persisted
            outputDirInput = persisted.outputDir
            platform.applyAppearance(persisted.theme)
        } catch let error as FfiError {
            settingsError = error.userMessage
        } catch {
            settingsError = error.localizedDescription
        }
    }

    func refreshSidecars() {
        settingsError = nil
        client.refreshSidecars()
    }

    func triggerYtDlpUpdate() {
        settingsError = nil
        do {
            try client.triggerYtDlpUpdate()
            showToast("Checking for yt-dlp updates…")
        } catch let error as FfiError {
            settingsError = error.userMessage
        } catch {
            settingsError = error.localizedDescription
        }
    }

    // MARK: - App Self-Update Actions

    /// Call once after the main window is shown; idempotent here and in the core.
    func startAutomaticAppUpdateChecks() {
        guard !hasStartedAutomaticAppUpdateChecks else { return }
        hasStartedAutomaticAppUpdateChecks = true
        client.startAutomaticAppUpdateChecks()
    }

    /// `reportResultInAlert` is used by the app menu: an `UpToDate` / `Failed` result shows an alert.
    func checkForAppUpdates(userInitiated: Bool = true, reportResultInAlert: Bool = false) {
        guard canCheckForAppUpdates else { return }
        appUpdateActionError = nil
        if userInitiated {
            // An explicit check re-surfaces a banner the user closed earlier this session.
            dismissedAppUpdateVersion = nil
        }
        isAwaitingMenuUpdateCheckResult = reportResultInAlert
        client.checkForAppUpdate(userInitiated: userInitiated)
    }

    func downloadAppUpdate() {
        appUpdateActionError = nil
        do {
            try client.downloadAppUpdate()
            appUpdateState = client.getAppUpdateState()
        } catch let error as FfiError {
            appUpdateActionError = error.userMessage
        } catch {
            appUpdateActionError = error.localizedDescription
        }
    }

    /// Runs the blocking `installAppUpdate()` off the main actor. On success relaunches the new
    /// bundle and quits; on failure shows the message inline in the banner.
    /// Returns the background task so tests can await it.
    @discardableResult
    func installAppUpdate() -> Task<Void, Never>? {
        guard !isInstallingAppUpdate else { return nil }
        appUpdateActionError = nil
        isInstallingAppUpdate = true
        let client = self.client
        return Task { [weak self] in
            let result: Result<AppUpdateInstallResult, any Error> = await Task.detached(priority: .userInitiated) {
                Result { try client.installAppUpdate() }
            }.value
            guard let self else { return }
            self.isInstallingAppUpdate = false
            switch result {
            case let .success(installResult):
                self.platform.relaunchAndTerminate(relaunchPath: installResult.relaunchPath)
            case let .failure(error):
                let message = (error as? FfiError)?.userMessage ?? error.localizedDescription
                // A failed install moves the core to `Failed { info }`, which the banner already
                // shows; refusals (`UpdateBlocked`) leave the state alone, so show those inline.
                let snapshot = client.getAppUpdateState()
                self.appUpdateState = snapshot
                if case .failed = snapshot {
                    self.appUpdateActionError = nil
                } else {
                    self.appUpdateActionError = message
                }
                self.platform.announceAccessibility(message)
            }
        }
    }

    func skipAppUpdateVersion() {
        guard let info = appUpdateState.updateInfo else { return }
        appUpdateActionError = nil
        do {
            try client.skipAppUpdateVersion(version: info.latestVersion)
            appUpdateState = client.getAppUpdateState()
        } catch let error as FfiError {
            appUpdateActionError = error.userMessage
        } catch {
            appUpdateActionError = error.localizedDescription
        }
    }

    /// ✕ on the banner: hide it for this version until next launch.
    func dismissAppUpdateBanner() {
        guard let info = appUpdateState.updateInfo else { return }
        dismissedAppUpdateVersion = info.latestVersion
        appUpdateActionError = nil
    }

    /// Opens the release page (Release Notes / Download / Download Manually).
    func openAppUpdateReleasePage() {
        guard let info = appUpdateState.updateInfo,
              let url = URL(string: info.releaseUrl) else { return }
        platform.openExternalURL(url)
    }

    // MARK: - Native Helpers

    func toggleActivityLog() {
        isActivityLogExpanded.toggle()
    }

    func toggleDownloadsSidebar() {
        isDownloadsSidebarOpen.toggle()
    }

    func copyActivityLog() {
        let joined = activityLogs.joined(separator: "\n")
        guard !joined.isEmpty else {
            showToast("Activity log is empty")
            return
        }
        platform.copyToClipboard(joined)
        showToast("Activity log copied")
    }

    func copyURL(_ url: String) {
        platform.copyToClipboard(url)
        showToast("URL copied")
    }

    func revealInFinder(paths: [String], fallbackDirectory: String) {
        platform.revealInFinder(paths: paths, fallbackDirectory: fallbackDirectory)
    }

    func openFullDiskAccessSettings() {
        platform.openFullDiskAccessSettings()
    }

    func showToast(_ message: String) {
        toastMessage = message
        toastDismissTask?.cancel()
        toastDismissTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(2.4))
            guard !Task.isCancelled else { return }
            self?.toastMessage = nil
        }
    }

    // MARK: - Core Event Handling

    func handle(_ event: DownloaderEvent) {
        switch event {
        case let .jobUpdated(job):
            let previousState = previousJobStates[job.id]
            upsertJob(job)
            if job.state.isActive || featuredJobId == nil || featuredJobId == job.id {
                featuredJobId = job.id
            }
            handleJobStateTransition(job: job, from: previousState)
            syncDockProgress()

        case let .jobLogAppended(jobId, line):
            guard let index = jobs.firstIndex(where: { $0.id == jobId }) else { return }
            var updated = jobs[index]
            updated.logs.append(line)
            if updated.logs.count > Self.maxLogLines {
                updated.logs.removeFirst(updated.logs.count - Self.maxLogLines)
            }
            jobs[index] = updated

        case let .fileCommitted(jobId, finalPath):
            guard let index = jobs.firstIndex(where: { $0.id == jobId }) else { return }
            var updated = jobs[index]
            if !updated.outputFiles.contains(finalPath) {
                updated.outputFiles.append(finalPath)
            }
            jobs[index] = updated

        case let .queueChanged(updatedJobs):
            jobs = updatedJobs
            for job in updatedJobs {
                previousJobStates[job.id] = job.state
            }
            if let active = updatedJobs.first(where: { $0.state.isActive }) {
                featuredJobId = active.id
            } else if let featuredJobId, !updatedJobs.contains(where: { $0.id == featuredJobId }) {
                self.featuredJobId = updatedJobs.last?.id
            }
            syncDockProgress()

        case let .sidecarStatusChanged(status):
            sidecarStatus = status

        case let .settingsChanged(newSettings):
            settings = newSettings
            outputDirInput = newSettings.outputDir
            platform.applyAppearance(newSettings.theme)

        case .historyChanged:
            reloadHistory()

        case let .appUpdateStateChanged(state):
            handleAppUpdateStateChange(state)
        }
    }

    // MARK: - Lifecycle

    func shutdown() {
        guard !hasShutDown else { return }
        hasShutDown = true
        toastDismissTask?.cancel()
        platform.resetDockProgress()
        client.shutdown()
    }

    // MARK: - Private Helpers

    private func handleAppUpdateStateChange(_ state: AppUpdateState) {
        appUpdateState = state

        switch state {
        case .readyToInstall, .failed:
            // Keep an inline action error (e.g. UpdateBlocked from Restart to Update) visible.
            break
        case .idle, .checking, .upToDate, .available, .downloading, .installing:
            appUpdateActionError = nil
        }

        guard isAwaitingMenuUpdateCheckResult else { return }
        switch state {
        case .checking:
            return
        case let .upToDate(currentVersion):
            isAwaitingMenuUpdateCheckResult = false
            platform.presentInfoAlert(
                title: "You’re up to date",
                message: "Dabbler \(currentVersion) is the latest version."
            )
        case let .failed(message, info) where info == nil:
            isAwaitingMenuUpdateCheckResult = false
            platform.presentInfoAlert(title: "Couldn’t check for updates", message: message)
        default:
            // Any other result (e.g. Available) is shown by the banner.
            isAwaitingMenuUpdateCheckResult = false
        }
    }

    private func upsertJob(_ snapshot: JobSnapshot) {
        previousJobStates[snapshot.id] = snapshot.state
        if let index = jobs.firstIndex(where: { $0.id == snapshot.id }) {
            jobs[index] = snapshot
        } else {
            jobs.append(snapshot)
        }
    }

    private func handleJobStateTransition(job: JobSnapshot, from previous: JobState?) {
        guard previous != job.state else { return }
        switch job.state {
        case .completed:
            let fileSummary = job.outputFiles.first.map { URL(fileURLWithPath: $0).lastPathComponent } ?? job.outputDir
            platform.notifyDockCompletion()
            platform.postCompletionNotification(title: job.displayTitle, outputSummary: fileSummary)
            platform.announceAccessibility("Download completed: \(job.displayTitle)")
        case .failed:
            let reason = job.error ?? job.statusMessage
            platform.postFailureNotification(title: job.displayTitle, reason: reason)
            platform.announceAccessibility("Download failed: \(reason)")
        default:
            break
        }
    }

    private func syncDockProgress() {
        guard let active = activeJob else {
            platform.updateDockProgress(percent: nil, isActive: false)
            return
        }
        platform.updateDockProgress(percent: active.displayPercent, isActive: true)
    }
}

// MARK: - Safe Offline / Test-Host Fallbacks

@MainActor
final class NoOpPlatformBridge: PlatformBridge {
    func pickOutputDirectory(initialPath: String?) -> String? { nil }
    func pickCookieFile(initialPath: String?) -> String? { nil }
    func revealInFinder(paths: [String], fallbackDirectory: String) {}
    func openFullDiskAccessSettings() {}
    func updateDockProgress(percent: Double?, isActive: Bool) {}
    func notifyDockCompletion() {}
    func resetDockProgress() {}
    func postCompletionNotification(title: String, outputSummary: String) {}
    func postFailureNotification(title: String, reason: String) {}
    func readClipboardString() -> String? { nil }
    func copyToClipboard(_ text: String) {}
    func applyAppearance(_ theme: ThemePreference) {}
    func announceAccessibility(_ message: String) {}
    func openExternalURL(_ url: URL) {}
    func presentInfoAlert(title: String, message: String) {}
    func relaunchAndTerminate(relaunchPath: String?) {}
}

private final class FallbackOfflineClient: DownloaderCore.DownloaderClientProtocol, @unchecked Sendable {
    private let errorMessage: String

    init(errorMessage: String) {
        self.errorMessage = errorMessage
    }

    func cancelJob(jobId: String) throws {}
    func checkForAppUpdate(userInitiated: Bool) {}
    func clearFinishedJobs() {}
    func clearHistory() throws {}
    func currentAppVersion() -> String {
        (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String) ?? "—"
    }
    func deleteHistoryEntry(id: String) throws {}
    func detectTarget(url: String) -> DownloadTarget? { nil }
    func downloadAppUpdate() throws {
        throw FfiError.UpdateBlocked(message: errorMessage)
    }
    func enqueueDownload(request: DownloadRequestDto) throws -> JobSnapshot {
        throw FfiError.Internal(message: errorMessage)
    }
    func getAppUpdateState() -> AppUpdateState { .idle }
    func getJob(jobId: String) -> JobSnapshot? { nil }
    func getSettings() -> AppSettingsDto {
        AppSettingsDto(
            outputDir: NSHomeDirectory() + "/Downloads",
            theme: .system,
            defaultYoutubeMode: .video,
            defaultYoutubeResolution: .p1080,
            defaultUseFirefoxCookies: false,
            maxConcurrentDownloads: 1,
            autoCheckYtDlpUpdates: true,
            autoDetectUrlTarget: true,
            allowSystemBinaries: false,
            autoCheckAppUpdates: true
        )
    }
    func getSidecarStatus() -> SidecarStatusDto {
        let missing = { (name: String) in
            ToolVersionInfo(name: name, available: false, version: nil, resolvedPath: nil, isUserUpdated: false)
        }
        return SidecarStatusDto(
            health: .missing,
            ytDlp: missing("yt-dlp"),
            ffmpeg: missing("ffmpeg"),
            deno: missing("deno"),
            summaryMessage: errorMessage
        )
    }
    func installAppUpdate() throws -> AppUpdateInstallResult {
        throw FfiError.UpdateBlocked(message: errorMessage)
    }
    func listHistory(limit: UInt32) throws -> [HistoryEntryDto] { [] }
    func listJobs() -> [JobSnapshot] { [] }
    func refreshSidecars() {}
    func removeJob(jobId: String) throws {}
    func retryJob(jobId: String) throws -> JobSnapshot {
        throw FfiError.Internal(message: errorMessage)
    }
    func setOutputDir(outputDir: String) throws -> String { outputDir }
    func shutdown() {}
    func skipAppUpdateVersion(version: String) throws {}
    func startAutomaticAppUpdateChecks() {}
    func supportedBrowsers() -> [BrowserInfo] { [] }
    func triggerYtDlpUpdate() throws {
        throw FfiError.Internal(message: errorMessage)
    }
    func updateSettings(settings: AppSettingsDto) throws -> AppSettingsDto { settings }
}
