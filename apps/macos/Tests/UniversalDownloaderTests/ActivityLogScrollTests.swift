import AppKit
import SwiftUI
import XCTest
@testable import Dabbler

@MainActor
final class ActivityLogScrollTests: XCTestCase {
    func testOpeningALongLogShowsTheLastLine() async throws {
        let store = DownloaderStore(client: MockDownloaderClient(), platform: SpyPlatformBridge())
        store.handle(.jobUpdated(job: .stub(state: .failed, logs: (1...300).map { "line \($0)" })))
        store.isActivityLogExpanded = true

        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 300), styleMask: .titled, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: ActivityLogDisclosure(store: store))
        defer { window.close() }
        window.contentView?.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(300))

        let scrollView = try XCTUnwrap(window.contentView.flatMap(findScrollView))
        let content = try XCTUnwrap(scrollView.documentView)
        XCTAssertGreaterThan(content.bounds.height, 1_000)
        XCTAssertEqual(scrollView.documentVisibleRect.maxY, content.bounds.maxY, accuracy: 30)
    }

    private func findScrollView(in view: NSView) -> NSScrollView? {
        (view as? NSScrollView) ?? view.subviews.lazy.compactMap(findScrollView).first
    }
}
