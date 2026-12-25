import AppKit
import Foundation
@preconcurrency import UserNotifications

@MainActor
final class NotificationService {
    private let isAvailable = Bundle.main.bundleURL.pathExtension == "app"

    func postDownloadCompleted(title: String, outputSummary: String) {
        post(
            identifier: "ud.completed.\(UUID().uuidString)",
            title: "Download Completed",
            body: "\(title)\n\(outputSummary)"
        )
    }

    func postDownloadFailed(title: String, reason: String) {
        post(
            identifier: "ud.failed.\(UUID().uuidString)",
            title: "Download Failed",
            body: "\(title): \(reason)"
        )
    }

    private func post(identifier: String, title: String, body: String) {
        guard isAvailable, let app = NSApp, !app.isActive else { return }

        // macOS refuses a notification added while its permission prompt is still open, so add it from
        // the completion handler. Once the user has answered, the handler runs without a new prompt.
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { @Sendable granted, _ in
            guard granted else { return }
            let content = UNMutableNotificationContent()
            content.title = title
            content.body = body
            content.sound = .default
            UNUserNotificationCenter.current().add(
                UNNotificationRequest(identifier: identifier, content: content, trigger: nil)
            )
        }
    }
}
