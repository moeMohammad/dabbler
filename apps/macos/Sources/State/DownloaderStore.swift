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

    // MARK: - Core-backed State

    var settings: AppSettingsDto
    var sidecarStatus: SidecarStatusDto
    var supportedBrowsers: [BrowserInfo]
    var jobs: [JobSnapshot]
    var history: [HistoryEntryDto]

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

    var hasFinishedJobs: Bool {
        jobs.contains { $0.state.isTerminal }
    }

    var isUpdatingYtDlp: Bool {
        sidecarStatus.health == .updating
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

    func submitDownload() {
        inlineError = nil

        if advancedCookieMode == .cookieFile &&
            cookieFilePath.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            let message = "Select a Netscape cookies.txt file or switch Advanced Cookies to None."
            inlineError = message
            platform.announceAccessibility(message)
            return
        }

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

    func retryJob(_ jobId: String) {
        inlineError = nil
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

    // MARK: - Native Helpers

    func toggleActivityLog() {
        isActivityLogExpanded.toggle()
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
        let percent = active.state == .downloading ? active.percent.map(Double.init) : nil
        platform.updateDockProgress(percent: percent, isActive: true)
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
}

private final class FallbackOfflineClient: DownloaderCore.DownloaderClientProtocol, @unchecked Sendable {
    private let errorMessage: String

    init(errorMessage: String) {
        self.errorMessage = errorMessage
    }

    func cancelJob(jobId: String) throws {}
    func clearFinishedJobs() {}
    func clearHistory() throws {}
    func deleteHistoryEntry(id: String) throws {}
    func detectTarget(url: String) -> DownloadTarget? { nil }
    func enqueueDownload(request: DownloadRequestDto) throws -> JobSnapshot {
        throw FfiError.Internal(message: errorMessage)
    }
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
            allowSystemBinaries: false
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
    func listHistory(limit: UInt32) throws -> [HistoryEntryDto] { [] }
    func listJobs() -> [JobSnapshot] { [] }
    func refreshSidecars() {}
    func removeJob(jobId: String) throws {}
    func retryJob(jobId: String) throws -> JobSnapshot {
        throw FfiError.Internal(message: errorMessage)
    }
    func setOutputDir(outputDir: String) throws -> String { outputDir }
    func shutdown() {}
    func supportedBrowsers() -> [BrowserInfo] { [] }
    func triggerYtDlpUpdate() throws {
        throw FfiError.Internal(message: errorMessage)
    }
    func updateSettings(settings: AppSettingsDto) throws -> AppSettingsDto { settings }
}
