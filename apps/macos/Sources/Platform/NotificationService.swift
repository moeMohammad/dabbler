import AppKit
import Foundation
@preconcurrency import UserNotifications

@MainActor
final class NotificationService {
    private var authorizationRequested = false
    private let isAvailable: Bool

    init(
        bundleIdentifier: String? = Bundle.main.bundleIdentifier,
        isRunningUnderTests: Bool = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil
    ) {
        self.isAvailable = !isRunningUnderTests
            && bundleIdentifier != nil
            && Bundle.main.bundleURL.pathExtension == "app"
    }

    func requestAuthorizationIfNeeded() {
        guard isAvailable, !authorizationRequested else { return }
        authorizationRequested = true
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    func postDownloadCompleted(title: String, outputSummary: String) {
        guard isAvailable, shouldPostBackgroundAlert else { return }
        requestAuthorizationIfNeeded()
        enqueue(
            identifier: "ud.completed.\(UUID().uuidString)",
            title: "Download Completed",
            body: "\(title)\n\(outputSummary)"
        )
    }

    func postDownloadFailed(title: String, reason: String) {
        guard isAvailable, shouldPostBackgroundAlert else { return }
        requestAuthorizationIfNeeded()
        enqueue(
            identifier: "ud.failed.\(UUID().uuidString)",
            title: "Download Failed",
            body: "\(title): \(reason)"
        )
    }

    private var shouldPostBackgroundAlert: Bool {
        guard let app = NSApp else { return false }
        return !app.isActive
    }

    private func enqueue(identifier: String, title: String, body: String) {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.sound = .default

        let request = UNNotificationRequest(identifier: identifier, content: content, trigger: nil)
        UNUserNotificationCenter.current().add(request) { _ in }
    }
}
