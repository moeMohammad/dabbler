import DownloaderCore
import Foundation
import XCTest

private final class SmokeEventListener: DownloaderEventListener, @unchecked Sendable {
    private let lock = NSLock()
    private var receivedEvents: [(isMainThread: Bool, event: DownloaderEvent)] = []
    private let sidecarExpectation: XCTestExpectation
    private var fulfilledSidecar = false

    init(sidecarExpectation: XCTestExpectation) {
        self.sidecarExpectation = sidecarExpectation
    }

    func onEvent(event: DownloaderEvent) {
        let onMain = Thread.isMainThread
        lock.lock()
        receivedEvents.append((isMainThread: onMain, event: event))
        let shouldFulfill: Bool
        if case .sidecarStatusChanged = event, !fulfilledSidecar {
            fulfilledSidecar = true
            shouldFulfill = true
        } else {
            shouldFulfill = false
        }
        lock.unlock()

        if shouldFulfill {
            sidecarExpectation.fulfill()
        }
    }

    func snapshotEvents() -> [(isMainThread: Bool, event: DownloaderEvent)] {
        lock.lock()
        defer { lock.unlock() }
        return receivedEvents
    }
}

final class DownloaderCoreSmokeTests: XCTestCase {
    private var temporaryHome: URL!
    private var originalHome: String?

    /// The core finds its profile through `HOME`, so point it at an empty folder, not the developer's own.
    override func setUpWithError() throws {
        temporaryHome = FileManager.default.temporaryDirectory
            .appendingPathComponent("dabbler-smoke-\(UUID().uuidString)")
        try FileManager.default.createDirectory(
            at: temporaryHome.appendingPathComponent("Downloads"),
            withIntermediateDirectories: true
        )
        originalHome = ProcessInfo.processInfo.environment["HOME"]
        setenv("HOME", temporaryHome.path, 1)
    }

    override func tearDownWithError() throws {
        if let originalHome {
            setenv("HOME", originalHome, 1)
        } else {
            unsetenv("HOME")
        }
        try FileManager.default.removeItem(at: temporaryHome)
    }

    func testRoundTripClientEventsValidationAndShutdown() throws {
        let sidecarExpectation = expectation(description: "Receives SidecarStatusChanged from Rust background thread")
        let listener = SmokeEventListener(sidecarExpectation: sidecarExpectation)

        let client = try DownloaderClient(bundledBinDir: nil, listener: listener)
        defer {
            client.shutdown()
        }

        // 1. Background startup sidecar probe fires SidecarStatusChanged off the main thread.
        wait(for: [sidecarExpectation], timeout: 5.0)
        let events = listener.snapshotEvents()
        let sidecarEvent = events.first {
            if case .sidecarStatusChanged = $0.event { return true }
            return false
        }
        XCTAssertNotNil(sidecarEvent, "Expected SidecarStatusChanged event")
        XCTAssertFalse(
            sidecarEvent?.isMainThread ?? true,
            "DownloaderEventListener.onEvent must be invoked on a Rust background thread"
        )

        // 2. URL target detection across the FFI boundary.
        XCTAssertEqual(
            client.detectTarget(url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            .youTube
        )
        XCTAssertEqual(
            client.detectTarget(url: "https://www.instagram.com/reel/C8x123/"),
            .instagram
        )
        XCTAssertNil(client.detectTarget(url: "https://vimeo.com/123456"))

        // 3. Discovery, settings, and sidecar status reads.
        let browsers = client.supportedBrowsers()
        XCTAssertTrue(browsers.contains(where: { $0.kind == .firefox }))
        XCTAssertTrue(browsers.contains(where: { $0.kind == .safari }))

        let settings = client.getSettings()
        XCTAssertEqual(settings.outputDir, temporaryHome.appendingPathComponent("Downloads").path)

        // App self-update API (docs/specs/APP_UPDATES.md §4): version is set and no check has run yet.
        XCTAssertFalse(client.currentAppVersion().isEmpty)
        XCTAssertEqual(client.getAppUpdateState(), .idle)

        let sidecarStatus = client.getSidecarStatus()
        XCTAssertEqual(sidecarStatus.ytDlp.name, "yt-dlp")
        XCTAssertEqual(sidecarStatus.ffmpeg.name, "ffmpeg")
        XCTAssertEqual(sidecarStatus.deno.name, "deno")

        // 4. Error marshaling: invalid URL throws FfiError.InvalidUrl.
        do {
            _ = try client.enqueueDownload(
                request: DownloadRequestDto(
                    target: .youTube,
                    url: "https://vimeo.com/999999",
                    outputDir: nil,
                    youtubeMode: .video,
                    resolution: .p1080,
                    cookies: .none
                )
            )
            XCTFail("Expected FfiError.InvalidUrl for unsupported host")
        } catch let error as FfiError {
            guard case .InvalidUrl(let message) = error else {
                XCTFail("Expected FfiError.InvalidUrl, got \(error)")
                return
            }
            XCTAssertFalse(message.isEmpty)
        }

        // 5. Error marshaling: unknown job throws FfiError.JobNotFound.
        do {
            try client.cancelJob(jobId: "nonexistent-smoke-job")
            XCTFail("Expected FfiError.JobNotFound")
        } catch let error as FfiError {
            guard case .JobNotFound(let message) = error else {
                XCTFail("Expected FfiError.JobNotFound, got \(error)")
                return
            }
            XCTAssertFalse(message.isEmpty)
        }

        // 6. Clean shutdown is idempotent.
        client.shutdown()
    }
}
