import DownloaderCore
import XCTest
@testable import Dabbler

final class MockDownloaderClient: DownloaderCore.DownloaderClientProtocol, @unchecked Sendable {
    var settings: AppSettingsDto
    var sidecarStatus: SidecarStatusDto
    var browsers: [BrowserInfo]
    var jobs: [JobSnapshot] = []
    var history: [HistoryEntryDto] = []

    var setOutputDirError: FfiError?
    var updateSettingsError: FfiError?
    var triggerYtDlpUpdateError: FfiError?
    var enqueueRequests: [DownloadRequestDto] = []
    var enqueueResult: Result<JobSnapshot, FfiError>?
    var retriedJobIds: [String] = []
    var shutdownCalls = 0

    // App self-update
    var appVersion = "1.2.0"
    var appUpdateState: AppUpdateState = .idle
    var startAutomaticAppUpdateChecksCalls = 0
    var checkForAppUpdateCalls: [Bool] = []
    var downloadAppUpdateCalls = 0
    var downloadAppUpdateError: FfiError?
    var installAppUpdateCalls = 0
    var installAppUpdateResult: Result<AppUpdateInstallResult, FfiError> = .success(AppUpdateInstallResult(relaunchPath: nil))
    var skippedAppVersions: [String] = []

    init(
        settings: AppSettingsDto = AppSettingsDto(
            outputDir: "/Users/test/Downloads",
            theme: .system,
            defaultYoutubeMode: .video,
            defaultYoutubeResolution: .p1080,
            defaultUseFirefoxCookies: false,
            maxConcurrentDownloads: 1,
            autoCheckYtDlpUpdates: true,
            autoDetectUrlTarget: true,
            allowSystemBinaries: false,
            autoCheckAppUpdates: true
        ),
        browsers: [BrowserInfo] = [
            BrowserInfo(kind: .firefox, displayName: "Firefox", detected: true),
            BrowserInfo(kind: .chrome, displayName: "Google Chrome", detected: true),
            BrowserInfo(kind: .safari, displayName: "Safari", detected: true),
            BrowserInfo(kind: .brave, displayName: "Brave", detected: false),
        ]
    ) {
        self.settings = settings
        self.browsers = browsers
        self.sidecarStatus = SidecarStatusDto(
            health: .ready,
            ytDlp: ToolVersionInfo(name: "yt-dlp", available: true, version: "2026.12.01", resolvedPath: "/bin/yt-dlp", isUserUpdated: false),
            ffmpeg: ToolVersionInfo(name: "ffmpeg", available: true, version: "7.1", resolvedPath: "/bin/ffmpeg", isUserUpdated: false),
            deno: ToolVersionInfo(name: "deno", available: true, version: "2.3.1", resolvedPath: "/bin/deno", isUserUpdated: false),
            summaryMessage: "All media tools ready."
        )
    }

    var cancelledJobIds: [String] = []

    func cancelJob(jobId: String) throws {
        cancelledJobIds.append(jobId)
    }

    func checkForAppUpdate(userInitiated: Bool) {
        checkForAppUpdateCalls.append(userInitiated)
    }

    func currentAppVersion() -> String {
        appVersion
    }

    func downloadAppUpdate() throws {
        downloadAppUpdateCalls += 1
        if let downloadAppUpdateError {
            throw downloadAppUpdateError
        }
        if let info = appUpdateState.updateInfo {
            appUpdateState = .downloading(info: info, downloadedBytes: 0, totalBytes: info.assetSize)
        }
    }

    func getAppUpdateState() -> AppUpdateState {
        appUpdateState
    }

    func installAppUpdate() throws -> AppUpdateInstallResult {
        installAppUpdateCalls += 1
        return try installAppUpdateResult.get()
    }

    func skipAppUpdateVersion(version: String) throws {
        skippedAppVersions.append(version)
        appUpdateState = .idle
    }

    func startAutomaticAppUpdateChecks() {
        startAutomaticAppUpdateChecksCalls += 1
    }

    func clearFinishedJobs() {
        jobs.removeAll { $0.state.isTerminal }
    }

    func clearHistory() throws {
        history.removeAll()
    }

    func deleteHistoryEntry(id: String) throws {
        history.removeAll { $0.id == id }
    }

    func detectTarget(url: String) -> DownloadTarget? {
        if url.contains("instagram.com") {
            return .instagram
        }
        if url.contains("youtube.com") || url.contains("youtu.be") {
            return .youTube
        }
        return nil
    }

    func enqueueDownload(request: DownloadRequestDto) throws -> JobSnapshot {
        enqueueRequests.append(request)
        if let result = enqueueResult {
            return try result.get()
        }
        let snapshot = JobSnapshot.stub(
            id: "job-\(enqueueRequests.count)",
            target: request.target,
            url: request.url,
            outputDir: request.outputDir ?? settings.outputDir,
            state: .queued
        )
        jobs.append(snapshot)
        return snapshot
    }

    func getJob(jobId: String) -> JobSnapshot? {
        jobs.first { $0.id == jobId }
    }

    func getSettings() -> AppSettingsDto {
        settings
    }

    func getSidecarStatus() -> SidecarStatusDto {
        sidecarStatus
    }

    func listHistory(limit: UInt32) throws -> [HistoryEntryDto] {
        Array(history.prefix(Int(limit)))
    }

    func listJobs() -> [JobSnapshot] {
        jobs
    }

    func refreshSidecars() {}

    func removeJob(jobId: String) throws {
        jobs.removeAll { $0.id == jobId }
    }

    func retryJob(jobId: String) throws -> JobSnapshot {
        retriedJobIds.append(jobId)
        return JobSnapshot.stub(id: jobId, state: .queued)
    }

    func setOutputDir(outputDir: String) throws -> String {
        if let setOutputDirError {
            throw setOutputDirError
        }
        settings.outputDir = outputDir
        return outputDir
    }

    func shutdown() {
        shutdownCalls += 1
    }

    func supportedBrowsers() -> [BrowserInfo] {
        browsers
    }

    func triggerYtDlpUpdate() throws {
        if let triggerYtDlpUpdateError {
            throw triggerYtDlpUpdateError
        }
    }

    func updateSettings(settings: AppSettingsDto) throws -> AppSettingsDto {
        if let updateSettingsError {
            throw updateSettingsError
        }
        self.settings = settings
        return settings
    }
}

@MainActor
final class SpyPlatformBridge: PlatformBridge {
    var clipboardText: String?
    var pickedCookieFile: String?
    var canReveal = true

    var lastDockUpdate: (percent: Double?, isActive: Bool)?
    var dockCompletionBounceCount = 0
    var dockResetCount = 0
    var completionNotifications: [(title: String, outputSummary: String)] = []
    var failureNotifications: [(title: String, reason: String)] = []
    var copiedStrings: [String] = []
    var appliedThemes: [ThemePreference] = []
    var announcements: [String] = []
    var openedURLs: [URL] = []
    var infoAlerts: [(title: String, message: String)] = []
    var relaunchRequests: [String?] = []

    func pickOutputDirectory(initialPath: String?) -> String? { nil }
    func pickCookieFile(initialPath: String?) -> String? { pickedCookieFile }
    func revealInFinder(paths: [String], fallbackDirectory: String) -> Bool { canReveal }
    func openFullDiskAccessSettings() {}
    func updateDockProgress(percent: Double?, isActive: Bool) { lastDockUpdate = (percent, isActive) }
    func notifyDockCompletion() { dockCompletionBounceCount += 1 }
    func resetDockProgress() { dockResetCount += 1 }
    func postCompletionNotification(title: String, outputSummary: String) {
        completionNotifications.append((title, outputSummary))
    }
    func postFailureNotification(title: String, reason: String) {
        failureNotifications.append((title, reason))
    }
    func readClipboardString() -> String? { clipboardText }
    func copyToClipboard(_ text: String) { copiedStrings.append(text) }
    func applyAppearance(_ theme: ThemePreference) { appliedThemes.append(theme) }
    func announceAccessibility(_ message: String) { announcements.append(message) }
    func openExternalURL(_ url: URL) { openedURLs.append(url) }
    func presentInfoAlert(title: String, message: String) { infoAlerts.append((title, message)) }
    func relaunchAndTerminate(relaunchPath: String?) { relaunchRequests.append(relaunchPath) }
}

extension JobSnapshot {
    static func stub(
        id: String = "job-1",
        target: DownloadTarget = .youTube,
        url: String = "https://youtube.com/watch?v=dQw4w9WgXcQ",
        title: String? = "Sample Video",
        formatSummary: String = "MP4 1080p",
        outputDir: String = "/Users/test/Downloads",
        outputFiles: [String] = [],
        state: JobState = .queued,
        statusMessage: String = "Queued",
        percent: Float? = nil,
        totalSize: String? = nil,
        speed: String? = nil,
        eta: String? = nil,
        playlistIndex: UInt32? = nil,
        playlistCount: UInt32? = nil,
        error: String? = nil,
        errorHint: String? = nil,
        logs: [String] = [],
        createdAtMs: Int64 = 1_700_000_000_000
    ) -> JobSnapshot {
        JobSnapshot(
            id: id,
            target: target,
            url: url,
            title: title,
            formatSummary: formatSummary,
            outputDir: outputDir,
            outputFiles: outputFiles,
            state: state,
            statusMessage: statusMessage,
            percent: percent,
            totalSize: totalSize,
            speed: speed,
            eta: eta,
            playlistIndex: playlistIndex,
            playlistCount: playlistCount,
            error: error,
            errorHint: errorHint,
            logs: logs,
            createdAtMs: createdAtMs
        )
    }
}

@MainActor
final class DownloaderStoreTests: XCTestCase {
    func testAutoSwitchesTabWhenInstagramURLPasted() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        spy.clipboardText = "https://www.instagram.com/reel/abc123/"
        let store = DownloaderStore(client: client, platform: spy)

        XCTAssertEqual(store.selectedTarget, .youTube)
        store.pasteURLFromClipboard()

        XCTAssertEqual(store.selectedTarget, .instagram)
        XCTAssertEqual(store.urlInput, "https://www.instagram.com/reel/abc123/")
        XCTAssertEqual(store.toastMessage, "Switched to Instagram")
    }

    func testRespectsDisabledAutoDetectUrlTarget() {
        var settings = MockDownloaderClient().settings
        settings.autoDetectUrlTarget = false
        let client = MockDownloaderClient(settings: settings)
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        store.updateURLInput("https://www.instagram.com/reel/abc123/")

        XCTAssertEqual(store.selectedTarget, .youTube)
        XCTAssertNil(store.toastMessage)
    }

    func testYouTubeAudioMp3HidesResolutionAndUpdatesCTA() {
        let store = DownloaderStore(client: MockDownloaderClient(), platform: SpyPlatformBridge())

        XCTAssertTrue(store.isResolutionVisible)
        XCTAssertEqual(store.primaryButtonTitle, "Download")

        store.youtubeMode = .audioMp3
        XCTAssertFalse(store.isResolutionVisible)
        XCTAssertEqual(store.primaryButtonTitle, "Download MP3")

        store.selectTarget(.instagram)
        XCTAssertFalse(store.isResolutionVisible)
        XCTAssertEqual(store.primaryButtonTitle, "Download")
    }

    func testCTABecomesAddToQueueWhileRunning() {
        let store = DownloaderStore(client: MockDownloaderClient(), platform: SpyPlatformBridge())
        XCTAssertEqual(store.primaryButtonTitle, "Download")

        let runningJob = JobSnapshot.stub(
            id: "active-1",
            state: .downloading,
            statusMessage: "Downloading",
            percent: 42.5
        )
        store.handle(.jobUpdated(job: runningJob))

        XCTAssertTrue(store.hasRunningJob)
        XCTAssertEqual(store.primaryButtonTitle, "Add to Queue")

        store.youtubeMode = .audioMp3
        XCTAssertEqual(store.primaryButtonTitle, "Add to Queue")
    }

    func testValidationErrorSurfacesCleanInlineMessage() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        client.enqueueResult = .failure(.InvalidUrl(message: "Enter a valid YouTube link."))
        let store = DownloaderStore(client: client, platform: spy)

        store.urlInput = "not-a-url"
        store.submitDownload()

        XCTAssertEqual(store.inlineError, "Enter a valid YouTube link.")
        XCTAssertEqual(spy.announcements.last, "Enter a valid YouTube link.")
        XCTAssertEqual(store.urlInput, "not-a-url")
    }

    func testPlaylistTitleAndOverallProgressFollowCurrentItem() {
        let spy = SpyPlatformBridge()
        let store = DownloaderStore(client: MockDownloaderClient(), platform: spy)
        var job = JobSnapshot.stub(
            title: "First", state: .downloading, percent: 40, playlistIndex: 1, playlistCount: 2
        )
        store.handle(.jobUpdated(job: job))
        XCTAssertEqual(store.heroPercentText, "20.0%")
        XCTAssertEqual(store.statusPhaseLabel, "Item 1 of 2 · Downloading")
        XCTAssertEqual(spy.lastDockUpdate?.percent, 20)

        job.state = .processing
        store.handle(.jobUpdated(job: job))
        XCTAssertEqual(store.heroPercentText, "50.0%")
        XCTAssertEqual(spy.lastDockUpdate?.percent, 50)

        job.outputFiles = ["First.mp4"]
        job.playlistIndex = 2
        job.state = .preparing
        job.percent = nil
        job.title = nil
        store.handle(.jobUpdated(job: job))
        XCTAssertEqual(store.statusCardJob?.displayTitle, "Item 2 of 2")
        XCTAssertEqual(store.heroPercentText, "50.0%")

        job.title = "Second"
        job.state = .downloading
        job.percent = 30
        store.handle(.jobUpdated(job: job))
        XCTAssertEqual(store.statusCardJob?.displayTitle, "Second")
        XCTAssertEqual(store.filteredSessionJobs.first?.displayTitle, "Second")
        XCTAssertEqual(store.filteredSessionJobs.first?.rowStatusSummary, "Item 2 of 2 · 65%")
        XCTAssertEqual(store.heroPercentText, "65.0%")
        XCTAssertEqual(spy.lastDockUpdate?.percent, 65)
        job.state = .processing
        store.handle(.jobUpdated(job: job))
        XCTAssertEqual(store.heroPercentText, "99.9%")
        job.state = .completed
        store.handle(.jobUpdated(job: job))
        XCTAssertEqual(store.heroPercentText, "100%")
        XCTAssertEqual(spy.lastDockUpdate?.isActive, false)
    }

    func testUnknownPlaylistLengthAndSingleFileProgress() {
        var job = JobSnapshot.stub(state: .downloading, percent: 32, playlistIndex: 3)
        XCTAssertEqual(job.itemLabel, "Item 3")
        XCTAssertEqual(job.displayPercent, 32)
        job.playlistIndex = nil
        XCTAssertNil(job.itemLabel)
        XCTAssertEqual(job.displayPercent, 32)
        job.percent = nil
        XCTAssertNil(job.displayPercent)
        job.state = .processing
        XCTAssertNil(job.displayPercent)
    }

    func testEventHandlingProgressCommitCompletionFailureAndSidecars() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        let store = DownloaderStore(client: client, platform: spy)

        // 1. Downloading progress event
        let downloading = JobSnapshot.stub(
            id: "j1",
            title: "Test Video",
            state: .downloading,
            statusMessage: "Downloading",
            percent: 64.2
        )
        store.handle(.jobUpdated(job: downloading))
        XCTAssertEqual(store.statusCardJob?.percent, 64.2)
        XCTAssertEqual(spy.lastDockUpdate?.isActive, true)
        XCTAssertEqual(spy.lastDockUpdate?.percent ?? -1, 64.2, accuracy: 0.05)

        // 2. Log line appended
        store.handle(.jobLogAppended(jobId: "j1", line: "[download] 64.2%"))
        XCTAssertEqual(store.activityLogs, ["[download] 64.2%"])

        // 3. Completed transition notifies Dock & NotificationCenter
        var completed = downloading
        completed.state = .completed
        completed.percent = 100
        completed.outputFiles = ["/Users/test/Downloads/video.mp4"]
        store.handle(.jobUpdated(job: completed))
        XCTAssertEqual(store.statusCardJob?.outputFiles, ["/Users/test/Downloads/video.mp4"])
        XCTAssertEqual(spy.dockCompletionBounceCount, 1)
        XCTAssertEqual(spy.completionNotifications.map(\.title), ["Test Video"])
        XCTAssertEqual(spy.completionNotifications.map(\.outputSummary), ["video.mp4"])
        XCTAssertEqual(spy.lastDockUpdate?.isActive, false)

        // 4. Failure with Safari FDA hint
        let failed = JobSnapshot.stub(
            id: "j2",
            state: .failed,
            error: "Operation not permitted: Cookies.binarycookies",
            errorHint: "macOS blocked access to Safari cookies. Grant Full Disk Access to Dabbler in System Settings > Privacy & Security, or use Firefox cookies instead."
        )
        store.handle(.jobUpdated(job: failed))
        XCTAssertEqual(spy.failureNotifications.map(\.reason), ["Operation not permitted: Cookies.binarycookies"])
        XCTAssertTrue(failed.isSafariFullDiskAccessHint)

        // 5. Sidecar status event
        var updatingStatus = client.sidecarStatus
        updatingStatus.health = .updating
        store.handle(.sidecarStatusChanged(status: updatingStatus))
        XCTAssertTrue(store.isUpdatingYtDlp)
        XCTAssertEqual(store.sidecarStatus.health, .updating)

        // 6. Shutdown resets Dock
        store.shutdown()
        XCTAssertEqual(client.shutdownCalls, 1)
        XCTAssertEqual(spy.dockResetCount, 1)
    }

    func testCycleThemePersistsAndAppliesAppearance() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        let store = DownloaderStore(client: client, platform: spy)

        XCTAssertEqual(store.settings.theme, .system)
        store.cycleTheme()
        XCTAssertEqual(store.settings.theme, .light)
        XCTAssertEqual(client.settings.theme, .light)

        store.cycleTheme()
        XCTAssertEqual(store.settings.theme, .dark)

        store.cycleTheme()
        XCTAssertEqual(store.settings.theme, .system)

        store.reapplyAppearance()
        XCTAssertEqual(spy.appliedThemes, [.system, .light, .dark, .system, .system])
    }

    func testCoreEventBridgeBuffersPreAttachAndDeliversOnMainActor() async {
        let bridge = CoreEventBridge()
        let client = MockDownloaderClient()

        var degradedStatus = client.sidecarStatus
        degradedStatus.health = .degraded
        degradedStatus.summaryMessage = "Deno missing"

        // Emit before store attaches (simulates startup probe firing inside DownloaderClient.init)
        bridge.onEvent(event: .sidecarStatusChanged(status: degradedStatus))

        let store = DownloaderStore(client: client, platform: SpyPlatformBridge(), eventBridge: bridge)
        // Yield to MainActor queue so buffered task executes
        await Task.yield()
        try? await Task.sleep(for: .milliseconds(30))

        XCTAssertEqual(store.sidecarStatus.health, .degraded)
        XCTAssertEqual(store.sidecarStatus.summaryMessage, "Deno missing")
    }

    func testActivityLogCapsAt2000LinesAndCopiesToClipboard() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        let store = DownloaderStore(client: client, platform: spy)

        let job = JobSnapshot.stub(id: "log-job", state: .downloading)
        store.handle(.jobUpdated(job: job))

        for i in 1...2_010 {
            store.handle(.jobLogAppended(jobId: "log-job", line: "line \(i)"))
        }

        XCTAssertEqual(store.activityLogs.count, 2_000)
        XCTAssertEqual(store.activityLogs.first, "line 11")
        XCTAssertEqual(store.activityLogs.last, "line 2010")

        store.copyActivityLog()
        XCTAssertEqual(spy.copiedStrings.count, 1)
        XCTAssertTrue(spy.copiedStrings[0].hasPrefix("line 11\n"))
        XCTAssertTrue(spy.copiedStrings[0].hasSuffix("\nline 2010"))
    }

    func testQueueFilterCountsOrderingAndHistoryDeduplication() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        let doneOlder = JobSnapshot.stub(id: "done-1", title: "Done One", state: .completed)
        let running = JobSnapshot.stub(id: "run-1", title: "Active Video", state: .downloading, percent: 55.0)
        let queued = JobSnapshot.stub(id: "queue-1", title: "Queued Video", state: .queued)
        let doneNewer = JobSnapshot.stub(id: "done-2", title: "Done Two", state: .failed)

        store.handle(.queueChanged(jobs: [doneOlder, running, queued, doneNewer]))

        client.history = [
            HistoryEntryDto(
                id: "done-1",
                target: .youTube,
                url: doneOlder.url,
                title: "Duplicate Session Entry",
                formatSummary: "MP4 1080p",
                outputDir: "/Users/test/Downloads",
                outputFiles: [],
                state: .completed,
                errorMessage: nil,
                usedCookies: false,
                createdAtMs: 1,
                finishedAtMs: 2
            ),
            HistoryEntryDto(
                id: "hist-1",
                target: .instagram,
                url: "https://instagram.com/reel/hist1/",
                title: "Saved Reel",
                formatSummary: "Instagram",
                outputDir: "/Users/test/Downloads",
                outputFiles: ["/Users/test/Downloads/reel.mp4"],
                state: .completed,
                errorMessage: nil,
                usedCookies: true,
                createdAtMs: 1,
                finishedAtMs: 2
            ),
        ]
        store.handle(.historyChanged)

        // Counts across all three filter tabs
        XCTAssertEqual(store.count(for: .all), 5)
        XCTAssertEqual(store.count(for: .active), 2)
        XCTAssertEqual(store.count(for: .history), 3)

        // Default `.all`: active & queued first (FIFO), then terminal newest-first, plus deduplicated history
        XCTAssertEqual(store.selectedQueueFilter, .all)
        XCTAssertEqual(store.filteredSessionJobs.map(\.id), ["run-1", "queue-1", "done-2", "done-1"])
        XCTAssertEqual(store.filteredHistoryEntries.map(\.id), ["hist-1"])

        // `.active`: only active & queued session jobs, no history entries
        store.selectedQueueFilter = .active
        XCTAssertEqual(store.filteredSessionJobs.map(\.id), ["run-1", "queue-1"])
        XCTAssertTrue(store.filteredHistoryEntries.isEmpty)

        // `.history`: terminal session jobs newest-first + deduplicated persisted history
        store.selectedQueueFilter = .history
        XCTAssertEqual(store.filteredSessionJobs.map(\.id), ["done-2", "done-1"])
        XCTAssertEqual(store.filteredHistoryEntries.map(\.id), ["hist-1"])
    }

    func testUnavailableFirefoxOffersExplicitAnonymousRetryWithoutChangingDefaults() {
        let client = MockDownloaderClient()
        client.settings.defaultUseFirefoxCookies = true
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())
        let job = JobSnapshot.stub(
            formatSummary: "MP4 720p", outputDir: "/Users/test/Videos", state: .failed,
            error: "Firefox cookies are unavailable.",
            errorHint: "macOS blocked access to your Firefox profile. Review Privacy & Security."
        )
        store.handle(.jobUpdated(job: job))
        XCTAssertEqual(store.statusPhaseLabel, "Download failed")
        XCTAssertEqual(store.retryLabel(for: job), "Retry with Firefox")
        XCTAssertTrue(client.enqueueRequests.isEmpty)
        XCTAssertFalse(store.canOfferFirefoxCookieRecovery(for: job))
        store.retryWithoutCookies(job: job)
        XCTAssertFalse(store.useFirefoxCookies)
        XCTAssertTrue(client.settings.defaultUseFirefoxCookies)
        XCTAssertEqual(client.enqueueRequests.count, 1)
        XCTAssertEqual(client.enqueueRequests.first?.cookies, CookieConfig.none)
        XCTAssertEqual(client.enqueueRequests.first?.url, job.url)
        XCTAssertEqual(client.enqueueRequests.first?.outputDir, job.outputDir)
        XCTAssertEqual(client.enqueueRequests.first?.resolution, .p720)
        XCTAssertTrue(client.retriedJobIds.isEmpty)
    }

    func testFirefoxFailureRetryUsesUpdatedSelectionAndOtherFailuresKeepOriginalRequest() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())
        let job = JobSnapshot.stub(
            id: "failed", formatSummary: "MP3 192K", state: .failed,
            error: "Firefox cookies are unavailable.", errorHint: "Open Firefox."
        )
        store.handle(.jobUpdated(job: job))
        XCTAssertFalse(store.canOfferFirefoxCookieRecovery(for: job))
        XCTAssertEqual(store.retryLabel(for: job), "Retry Without Cookies")
        store.retryJob(job.id)
        XCTAssertEqual(client.enqueueRequests.last?.cookies, CookieConfig.none)
        store.selectAlternateBrowser(.brave)
        XCTAssertEqual(store.retryLabel(for: job), "Retry with Brave")
        store.retryJob(job.id)
        XCTAssertEqual(client.enqueueRequests.last?.cookies, .browser(browser: .brave))
        XCTAssertEqual(client.enqueueRequests.last?.youtubeMode, .audioMp3)
        store.selectAdvancedCookieMode(.cookieFile)
        store.retryJob(job.id)
        XCTAssertNotNil(store.inlineError)
        XCTAssertEqual(client.enqueueRequests.count, 2)
        store.setCookieFilePath("/tmp/test-cookies.txt")
        store.retryJob(job.id)
        XCTAssertEqual(client.enqueueRequests.last?.cookies, .cookieFile(path: "/tmp/test-cookies.txt"))
        store.setUseFirefoxCookies(true)
        store.retryJob(job.id)
        XCTAssertEqual(client.retriedJobIds, [job.id])
        store.setUseFirefoxCookies(false)
        let other = JobSnapshot.stub(id: "other", state: .failed, error: "Network unavailable")
        store.handle(.jobUpdated(job: other))
        store.retryJob(other.id)
        XCTAssertEqual(client.retriedJobIds, [job.id, other.id])
    }

    func testSwitchToFirefoxCookiesAndRetryEnablesFirefoxAndReenqueues() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        let store = DownloaderStore(client: client, platform: spy)

        // Start with alternate browser selected (Firefox cookies disabled)
        store.selectAlternateBrowser(.safari)
        XCTAssertFalse(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .otherBrowser)

        let failedJob = JobSnapshot.stub(
            id: "failed-ig",
            target: .instagram,
            url: "https://www.instagram.com/reel/private123/",
            formatSummary: "Instagram",
            outputDir: "/Users/test/Videos",
            state: .failed,
            error: "Login required",
            errorHint: "Try enabling Firefox cookies in Dabbler and retrying."
        )
        store.handle(.jobUpdated(job: failedJob))

        XCTAssertTrue(store.canOfferFirefoxCookieRecovery(for: failedJob))

        store.switchToFirefoxCookiesAndRetry(job: failedJob)

        XCTAssertTrue(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .none)
        XCTAssertEqual(store.effectiveCookieConfig, .firefoxDefault)
        XCTAssertEqual(store.selectedTarget, .instagram)
        XCTAssertTrue(store.canOfferFirefoxCookieRecovery(for: failedJob))

        XCTAssertEqual(client.enqueueRequests.count, 1)
        let retriedRequest = client.enqueueRequests[0]
        XCTAssertEqual(retriedRequest.target, .instagram)
        XCTAssertEqual(retriedRequest.url, "https://www.instagram.com/reel/private123/")
        XCTAssertEqual(retriedRequest.outputDir, "/Users/test/Videos")
        XCTAssertEqual(retriedRequest.cookies, .firefoxDefault)
        XCTAssertEqual(store.toastMessage, "Retrying with Firefox cookies")
    }

    func testSwitchToFirefoxCookiesAndRetryInfersYouTubeFormatAndResolution() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        let failedMp3 = JobSnapshot.stub(
            id: "failed-mp3",
            target: .youTube,
            url: "https://youtube.com/watch?v=abc",
            formatSummary: "MP3 192k",
            state: .failed,
            errorHint: "Sign in to confirm you're not a bot. Try Firefox cookies."
        )
        store.switchToFirefoxCookiesAndRetry(job: failedMp3)
        XCTAssertEqual(client.enqueueRequests.last?.youtubeMode, .audioMp3)
        XCTAssertEqual(client.enqueueRequests.last?.cookies, .firefoxDefault)

        store.setUseFirefoxCookies(false)
        let failed720 = JobSnapshot.stub(
            id: "failed-720",
            target: .youTube,
            url: "https://youtube.com/watch?v=def",
            formatSummary: "MP4 720p",
            state: .failed,
            errorHint: "Use Firefox cookies."
        )
        store.switchToFirefoxCookiesAndRetry(job: failed720)
        XCTAssertEqual(client.enqueueRequests.last?.youtubeMode, .video)
        XCTAssertEqual(client.enqueueRequests.last?.resolution, .p720)
    }

    func testIdlePresenterPropertiesQuietLabelsAndLogClassification() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        // Idle deterministic presenter properties
        XCTAssertNil(store.statusCardJob)
        XCTAssertEqual(store.heroPercentText, "—")
        XCTAssertEqual(store.statusPhaseLabel, "Ready when you are.")

        XCTAssertEqual(SidecarHealth.ready.chipLabel, "Tools: Ready")

        // Active & terminal row status summaries
        let downloading = JobSnapshot.stub(state: .downloading, percent: 64.2)
        XCTAssertEqual(downloading.rowStatusSummary, "Downloading 64%")
        XCTAssertEqual(JobSnapshot.stub(state: .queued).rowStatusSummary, "Queued")
        XCTAssertEqual(JobSnapshot.stub(state: .completed).rowStatusSummary, "Completed")
        XCTAssertEqual(JobSnapshot.stub(state: .failed).rowStatusSummary, "Failed")

        // Restrained log line classification (only the core's error and warning lines highlighted)
        XCTAssertEqual(TerminalLineKind.classify("yt-dlp error: Video unavailable"), .error)
        XCTAssertEqual(TerminalLineKind.classify("Download failed: ERROR: Video unavailable"), .error)
        XCTAssertEqual(TerminalLineKind.classify("File commit failed: disk full"), .error)
        XCTAssertEqual(TerminalLineKind.classify("yt-dlp warning: Falling back to standard format"), .warning)
        XCTAssertEqual(TerminalLineKind.classify("Output: /Users/test/NIGHT TERROR"), .plain)
        XCTAssertEqual(TerminalLineKind.classify("[download]  64.2% of 42.8MiB at 3.4MiB/s ETA 00:12"), .plain)
        XCTAssertEqual(TerminalLineKind.classify("[Merger] Merging formats into \"out.mp4\""), .plain)
        XCTAssertEqual(TerminalLineKind.classify("[youtube] Extracting URL"), .plain)
    }

    func testHeaderToolStatusVisibilityHidesReadyAndChecking() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        // Ready is hidden in resting header
        XCTAssertEqual(store.sidecarStatus.health, .ready)
        XCTAssertFalse(store.isToolStatusVisibleInHeader)

        // Checking is hidden in resting header
        var status = client.sidecarStatus
        status.health = .checking
        store.handle(.sidecarStatusChanged(status: status))
        XCTAssertFalse(store.isToolStatusVisibleInHeader)

        // Updating is shown
        status.health = .updating
        store.handle(.sidecarStatusChanged(status: status))
        XCTAssertTrue(store.isToolStatusVisibleInHeader)
        XCTAssertEqual(store.sidecarStatus.health.quietHeaderLabel, "Updating…")

        // Degraded is shown
        status.health = .degraded
        store.handle(.sidecarStatusChanged(status: status))
        XCTAssertTrue(store.isToolStatusVisibleInHeader)
        XCTAssertEqual(store.sidecarStatus.health.quietHeaderLabel, "Tools Issue")

        // Missing is shown
        status.health = .missing
        store.handle(.sidecarStatusChanged(status: status))
        XCTAssertTrue(store.isToolStatusVisibleInHeader)
        XCTAssertEqual(store.sidecarStatus.health.quietHeaderLabel, "Tools Issue")
    }

    func testDownloadsSidebarDefaultsClosedTogglesAndTracksClosedActiveBadge() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        // Starts closed with no active count badge
        XCTAssertFalse(store.isDownloadsSidebarOpen)
        XCTAssertEqual(store.activeAndQueuedCount, 0)
        XCTAssertFalse(store.showClosedSidebarActiveBadge)

        // Enqueued/running jobs activate the closed-sidebar badge
        let running = JobSnapshot.stub(id: "r1", state: .downloading, percent: 35.0)
        let queued = JobSnapshot.stub(id: "q1", state: .queued)
        store.handle(.queueChanged(jobs: [running, queued]))

        XCTAssertEqual(store.activeAndQueuedCount, 2)
        XCTAssertTrue(store.showClosedSidebarActiveBadge)

        // Opening the sidebar hides the closed-state badge
        store.toggleDownloadsSidebar()
        XCTAssertTrue(store.isDownloadsSidebarOpen)
        XCTAssertFalse(store.showClosedSidebarActiveBadge)

        // Closing again restores the badge while active work remains
        store.toggleDownloadsSidebar()
        XCTAssertFalse(store.isDownloadsSidebarOpen)
        XCTAssertTrue(store.showClosedSidebarActiveBadge)

        // Once all jobs are terminal, badge clears
        let done = JobSnapshot.stub(id: "r1", state: .completed, percent: 100)
        store.handle(.queueChanged(jobs: [done]))
        XCTAssertEqual(store.activeAndQueuedCount, 0)
        XCTAssertFalse(store.showClosedSidebarActiveBadge)
    }

    func testClickedDownloadStaysInStatusCardWhileAnotherRuns() {
        let spy = SpyPlatformBridge()
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: spy)
        let failed = JobSnapshot.stub(id: "failed", state: .failed, error: "Video unavailable", logs: ["why"])
        let running = JobSnapshot.stub(id: "running", state: .downloading, percent: 20)
        store.handle(.queueChanged(jobs: [failed, running]))
        XCTAssertEqual(store.statusCardJob?.id, "running")

        store.focusSessionJob("failed")
        XCTAssertEqual(store.statusCardJob?.id, "failed")
        XCTAssertEqual(store.activityLogs, ["why"])

        // Progress of the running job neither takes the card back nor loses the Dock and Cancel.
        store.handle(.jobUpdated(job: JobSnapshot.stub(id: "running", state: .downloading, percent: 30)))
        XCTAssertEqual(store.statusCardJob?.id, "failed")
        XCTAssertEqual(spy.lastDockUpdate?.percent, 30)
        store.cancelActiveJob()
        XCTAssertEqual(client.cancelledJobIds, ["running"])

        store.focusSessionJob("running")
        XCTAssertEqual(store.statusCardJob?.id, "running")

        store.focusSessionJob("failed")
        store.urlInput = "https://youtube.com/watch?v=dQw4w9WgXcQ"
        store.submitDownload()
        XCTAssertNotEqual(store.statusCardJob?.id, "failed")
    }

    func testRevealInFinderSaysWhenFileAndFolderAreGone() {
        let spy = SpyPlatformBridge()
        let store = DownloaderStore(client: MockDownloaderClient(), platform: spy)

        store.revealInFinder(paths: ["/x/a.mp4"], fallbackDirectory: "/x")
        XCTAssertNil(store.toastMessage)

        spy.canReveal = false
        store.revealInFinder(paths: ["/x/a.mp4"], fallbackDirectory: "/x")
        XCTAssertEqual(store.toastMessage, "The file and its folder are no longer available")

        let gone = NSTemporaryDirectory() + UUID().uuidString
        XCTAssertFalse(FinderBridge.reveal(paths: [gone + "/a.mp4"], fallbackDirectory: gone))
    }

    func testMenuAndToolbarFailuresShowAToastInTheMainWindow() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        client.triggerYtDlpUpdateError = .UpdateBlocked(message: "Cannot update yt-dlp while downloads are active.")
        store.triggerYtDlpUpdate()
        XCTAssertEqual(store.toastMessage, "Cannot update yt-dlp while downloads are active.")
        XCTAssertEqual(store.settingsError, "Cannot update yt-dlp while downloads are active.")

        client.updateSettingsError = .Internal(message: "Could not save settings.")
        store.cycleTheme()
        XCTAssertEqual(store.toastMessage, "Could not save settings.")
        XCTAssertEqual(store.settings.theme, .system)
    }

    func testChangingASettingKeepsATypedOutputFolder() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        store.outputDirInput = "/Users/test/Vid"
        store.cycleTheme()
        XCTAssertEqual(store.outputDirInput, "/Users/test/Vid")
        store.handle(.settingsChanged(settings: client.settings))
        XCTAssertEqual(store.outputDirInput, "/Users/test/Vid")

        // Without a draft the field follows the saved folder.
        store.commitOutputDir("/Users/test/Videos")
        client.settings.outputDir = "/Users/test/Movies"
        store.handle(.settingsChanged(settings: client.settings))
        XCTAssertEqual(store.outputDirInput, "/Users/test/Movies")
    }

    func testOutputFolderErrorShowsInMainWindowAndSettings() {
        let client = MockDownloaderClient()
        client.setOutputDirError = .OutputDirectoryUnavailable(message: "Folder is not writable.")
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        store.commitOutputDir("/nope")
        XCTAssertEqual(store.inlineError, "Folder is not writable.")
        XCTAssertEqual(store.settingsError, "Folder is not writable.")

        client.setOutputDirError = nil
        store.commitOutputDir("/Users/test/Videos")
        XCTAssertNil(store.inlineError)
        XCTAssertNil(store.settingsError)
    }
}
