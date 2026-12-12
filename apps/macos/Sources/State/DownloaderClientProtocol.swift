import AppKit
import DownloaderCore
import Foundation
import SwiftUI

/// Production uses `DownloaderCore.DownloaderClient`, which conforms to
/// `DownloaderCore.DownloaderClientProtocol`. Unit tests inject a mock conforming to this protocol.
public typealias CoreDownloaderClient = any DownloaderCore.DownloaderClientProtocol

enum AdvancedCookieMode: String, CaseIterable, Identifiable, Sendable {
    case none
    case otherBrowser
    case cookieFile

    var id: String { rawValue }

    var label: String {
        switch self {
        case .none:
            return "None"
        case .otherBrowser:
            return "Other Browser"
        case .cookieFile:
            return "Netscape cookies.txt"
        }
    }
}

extension FfiError {
    /// Extracts the clean user-facing message produced by `downloader-core` without enum debug noise.
    var userMessage: String {
        switch self {
        case let .InvalidUrl(message),
             let .InvalidOptions(message),
             let .OutputDirectoryUnavailable(message),
             let .SidecarUnavailable(message),
             let .JobNotFound(message),
             let .UpdateBlocked(message),
             let .Internal(message):
            return message
        }
    }
}

extension DownloadTarget {
    var displayName: String {
        switch self {
        case .youTube:
            return "YouTube"
        case .instagram:
            return "Instagram"
        }
    }

    var inputPromptLabel: String {
        switch self {
        case .youTube:
            return "PASTE A YOUTUBE LINK"
        case .instagram:
            return "PASTE AN INSTAGRAM LINK"
        }
    }

    var placeholderURL: String {
        switch self {
        case .youTube:
            return "https://youtube.com/watch?v=..."
        case .instagram:
            return "https://instagram.com/reel/..."
        }
    }

    var symbolName: String {
        switch self {
        case .youTube:
            return "play.rectangle.fill"
        case .instagram:
            return "camera.aperture"
        }
    }
}

extension YouTubeMode {
    var displayName: String {
        switch self {
        case .video:
            return "Video"
        case .audioMp3:
            return "Audio MP3"
        }
    }
}

extension VideoResolution {
    static let allChoices: [VideoResolution] = [.p1080, .p720, .p480]

    var displayName: String {
        switch self {
        case .p1080:
            return "1080p"
        case .p720:
            return "720p"
        case .p480:
            return "480p"
        }
    }
}

extension ThemePreference {
    static let allChoices: [ThemePreference] = [.system, .light, .dark]

    var displayName: String {
        switch self {
        case .system:
            return "System"
        case .light:
            return "Light"
        case .dark:
            return "Dark"
        }
    }

    var symbolName: String {
        switch self {
        case .system:
            return "circle.lefthalf.filled"
        case .light:
            return "sun.max.fill"
        case .dark:
            return "moon.fill"
        }
    }

    var next: ThemePreference {
        switch self {
        case .system:
            return .light
        case .light:
            return .dark
        case .dark:
            return .system
        }
    }

    var colorScheme: ColorScheme? {
        switch self {
        case .system:
            return nil
        case .light:
            return .light
        case .dark:
            return .dark
        }
    }

    @MainActor
    var nsAppearance: NSAppearance? {
        switch self {
        case .system:
            return nil
        case .light:
            return NSAppearance(named: .aqua)
        case .dark:
            return NSAppearance(named: .darkAqua)
        }
    }
}

extension JobState {
    var isActive: Bool {
        switch self {
        case .preparing, .downloading, .processing:
            return true
        case .queued, .completed, .failed, .cancelled:
            return false
        }
    }

    var isTerminal: Bool {
        switch self {
        case .completed, .failed, .cancelled:
            return true
        case .queued, .preparing, .downloading, .processing:
            return false
        }
    }

    var pillLabel: String {
        switch self {
        case .queued:
            return "Queued"
        case .preparing:
            return "Preparing"
        case .downloading:
            return "Running"
        case .processing:
            return "Processing"
        case .completed:
            return "Done"
        case .failed:
            return "Error"
        case .cancelled:
            return "Cancelled"
        }
    }
}

extension SidecarHealth {
    var chipLabel: String {
        switch self {
        case .checking:
            return "Tools: Checking"
        case .ready:
            return "Tools: Ready"
        case .updating:
            return "Tools: Updating"
        case .degraded, .missing:
            return "Tools Issue"
        }
    }

    var hasIssue: Bool {
        switch self {
        case .degraded, .missing:
            return true
        case .checking, .ready, .updating:
            return false
        }
    }
}

extension JobSnapshot: @retroactive Identifiable {}
extension HistoryEntryDto: @retroactive Identifiable {}

extension BrowserInfo: @retroactive Identifiable {
    public var id: BrowserKind { kind }
}

extension JobSnapshot {
    var displayTitle: String {
        if let title, !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return title
        }
        return url
    }

    var isSafariFullDiskAccessHint: Bool {
        guard let errorHint else { return false }
        return errorHint.localizedCaseInsensitiveContains("Full Disk Access")
    }
}

extension HistoryEntryDto {
    var displayTitle: String {
        if let title, !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return title
        }
        return url
    }
}
