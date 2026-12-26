import AppKit
import SwiftUI
import XCTest
@testable import Dabbler

/// The capture column stays in the middle of the main pane, whatever the window width, the Downloads
/// sidebar or the length of the save folder path, so its buttons are never cut off.
@MainActor
final class MainColumnCenteringTests: XCTestCase {
    private static let maxColumnWidth: CGFloat = 660
    private static let url = "https://youtu.be/dQw4w9WgXcQ"

    private struct Measurement {
        let paneWidth: CGFloat
        /// Space between each edge of the pane and the URL and folder fields.
        let gaps: [(left: CGFloat, right: CGFloat)]
    }

    func testColumnIsCenteredWithAShortFolderPath() async throws {
        try await assertCentered(outputDir: "/Users/me/Downloads")
    }

    func testColumnIsCenteredWithALongFolderPath() async throws {
        try await assertCentered(outputDir: "/Users/me/" + String(repeating: "Media Archive/", count: 20) + "Downloads")
    }

    private func assertCentered(outputDir: String) async throws {
        // Below its maximum the column fills the pane, which gives each field's own insets.
        let reference = try await measure(width: 640, sidebarOpen: false, outputDir: outputDir)
        XCTAssertLessThanOrEqual(reference.paneWidth, Self.maxColumnWidth)

        for (width, sidebarOpen) in [(CGFloat(720), false), (1080, false), (1080, true)] {
            let measured = try await measure(width: width, sidebarOpen: sidebarOpen, outputDir: outputDir)
            XCTAssertEqual(measured.paneWidth < width - 100, sidebarOpen)
            let margin = (measured.paneWidth - Self.maxColumnWidth) / 2
            XCTAssertGreaterThan(margin, 0)
            for (gap, inset) in zip(measured.gaps, reference.gaps) {
                let context = "width \(width), sidebar open: \(sidebarOpen)"
                XCTAssertEqual(gap.left, inset.left + margin, accuracy: 1.5, context)
                XCTAssertEqual(gap.right, inset.right + margin, accuracy: 1.5, context)
            }
        }
    }

    private func measure(width: CGFloat, sidebarOpen: Bool, outputDir: String) async throws -> Measurement {
        let client = MockDownloaderClient()
        client.settings.outputDir = outputDir
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())
        store.updateURLInput(Self.url)
        store.isDownloadsSidebarOpen = sidebarOpen

        let size = NSSize(width: width, height: 900)
        let window = NSWindow(contentRect: NSRect(origin: .zero, size: size), styleMask: .titled, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: ContentView(store: store))
        window.setContentSize(size)
        defer { window.close() }
        window.contentView?.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(300))

        let content = try XCTUnwrap(window.contentView)
        XCTAssertEqual(content.frame.width, width)
        let fields = try [Self.url, outputDir].map { text in
            try XCTUnwrap(findTextField(in: content, text: text), "no text field shows \(text)")
        }
        let pane = try XCTUnwrap(fields[0].enclosingScrollView?.contentView)
        let paneFrame = pane.convert(pane.bounds, to: nil)
        return Measurement(
            paneWidth: paneFrame.width,
            gaps: fields.map { field in
                let frame = field.convert(field.bounds, to: nil)
                return (left: frame.minX - paneFrame.minX, right: paneFrame.maxX - frame.maxX)
            }
        )
    }

    private func findTextField(in view: NSView, text: String) -> NSTextField? {
        if let field = view as? NSTextField, field.stringValue == text {
            return field
        }
        return view.subviews.lazy.compactMap { self.findTextField(in: $0, text: text) }.first
    }
}
