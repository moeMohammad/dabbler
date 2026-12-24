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
            return "cookies.txt"
        }
    }
}

enum QueueFilter: String, CaseIterable, Identifiable, Sendable {
    case all
    case active
    case history

    var id: String { rawValue }

    var label: String {
        switch self {
        case .all:
            return "All"
        case .active:
            return "Active"
        case .history:
            return "History"
        }
    }
}

/// Restrained Activity Log classification: plain text by default, highlighting only errors and warnings.
enum TerminalLineKind: Equatable, Sendable {
    case error
    case warning
    case plain

    static func classify(_ line: String) -> TerminalLineKind {
        if line.contains("ERROR") {
            return .error
        }
        if line.contains("WARNING") {
            return .warning
        }
        return .plain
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
            return "Paste a YouTube link"
        case .instagram:
            return "Paste an Instagram link"
        }
    }

    var placeholderURL: String {
        switch self {
        case .youTube:
            return "Paste a YouTube link..."
        case .instagram:
            return "Paste an Instagram link..."
        }
    }
}

extension YouTubeMode {
    static let allChoices: [YouTubeMode] = [.video, .audioMp3]

    var displayName: String {
        switch self {
        case .video:
            return "Video"
        case .audioMp3:
            return "Audio MP3"
        }
    }

    var settingsDisplayName: String {
        switch self {
        case .video:
            return "Video (MP4)"
        case .audioMp3:
            return "Audio MP3 (192 kbps)"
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
            return "sun.max"
        case .dark:
            return "moon"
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

    var quietStatusLabel: String {
        switch self {
        case .queued:
            return "Queued"
        case .preparing:
            return "Preparing"
        case .downloading:
            return "Downloading"
        case .processing:
            return "Processing"
        case .completed:
            return "Completed"
        case .failed:
            return "Failed"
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

    var quietHeaderLabel: String {
        switch self {
        case .checking:
            return "Checking"
        case .ready:
            return "Ready"
        case .updating:
            return "Updating…"
        case .degraded, .missing:
            return "Tools Issue"
        }
    }

    /// Show tool status in the top header only when actively updating or when a tool issue needs attention.
    var isVisibleInHeader: Bool {
        switch self {
        case .updating, .degraded, .missing:
            return true
        case .checking, .ready:
            return false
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

// MARK: - App Self-Update Presentation (docs/specs/APP_UPDATES.md §5)

extension AppUpdateState {
    /// The offered release, for every state that carries one.
    var updateInfo: AppUpdateInfo? {
        switch self {
        case .idle, .checking, .upToDate:
            return nil
        case let .available(info),
             let .downloading(info, _, _),
             let .readyToInstall(info),
             let .installing(info):
            return info
        case let .failed(_, info):
            return info
        }
    }

    /// States in which the core ignores a new check, so the UI disables "Check for Updates".
    var blocksNewCheck: Bool {
        switch self {
        case .checking, .downloading, .readyToInstall, .installing:
            return true
        case .idle, .upToDate, .available, .failed:
            return false
        }
    }

    /// Whether this state is ever represented by the update banner (before session dismissal).
    var hasBanner: Bool {
        switch self {
        case .available, .downloading, .readyToInstall, .installing:
            return true
        case let .failed(_, info):
            return info != nil
        case .idle, .checking, .upToDate:
            return false
        }
    }

    /// "{n}% ({x} MB of {y} MB)" while downloading; `nil` in any other state.
    var downloadProgressDetail: String? {
        guard case let .downloading(info, downloadedBytes, totalBytes) = self else { return nil }
        let total = totalBytes ?? info.assetSize
        let downloadedText = Self.formatMegabytes(downloadedBytes)
        guard let total, total > 0 else {
            return "(\(downloadedText))"
        }
        let percent = Int((min(Double(downloadedBytes) / Double(total), 1.0) * 100).rounded(.down))
        return "\(percent)% (\(downloadedText) of \(Self.formatMegabytes(total)))"
    }

    /// Fraction in `0...1` for the banner progress bar, or `nil` when the size is unknown.
    var downloadFraction: Double? {
        guard case let .downloading(info, downloadedBytes, totalBytes) = self,
              let total = totalBytes ?? info.assetSize,
              total > 0 else { return nil }
        return min(max(Double(downloadedBytes) / Double(total), 0), 1)
    }

    /// Main banner sentence per spec §5.
    var bannerMessage: String? {
        switch self {
        case let .available(info):
            return "Dabbler \(info.latestVersion) is available"
        case let .downloading(info, _, _):
            if let fraction = downloadFraction {
                return "Downloading \(info.latestVersion)… \(Int((fraction * 100).rounded(.down)))%"
            }
            return "Downloading \(info.latestVersion)…"
        case let .readyToInstall(info):
            return "Dabbler \(info.latestVersion) is ready"
        case .installing:
            return "Installing update…"
        case let .failed(message, info):
            return info == nil ? nil : "Update failed: \(message)"
        case .idle, .checking, .upToDate:
            return nil
        }
    }

    /// Hover detail for the compact banner message (installed version, MB progress, full error).
    var bannerTooltip: String? {
        switch self {
        case let .available(info):
            return "You have \(info.currentVersion)"
        case .downloading:
            return downloadProgressDetail
        case let .failed(message, _):
            return message
        default:
            return nil
        }
    }

    /// Status line under "Version X" in Settings → Tools → App Updates.
    var settingsStatusLine: String? {
        switch self {
        case .idle:
            return nil
        case .checking:
            return "Checking…"
        case .upToDate:
            return "Dabbler is up to date."
        case let .available(info):
            return "Version \(info.latestVersion) is available."
        case let .downloading(info, _, _):
            let detail = downloadProgressDetail.map { " \($0)" } ?? ""
            return "Downloading \(info.latestVersion)…\(detail)"
        case let .readyToInstall(info):
            return "Version \(info.latestVersion) is ready to install."
        case .installing:
            return "Installing update…"
        case let .failed(message, _):
            return message
        }
    }

    private static func formatMegabytes(_ bytes: UInt64) -> String {
        let formatter = ByteCountFormatter()
        formatter.allowedUnits = [.useMB]
        formatter.countStyle = .file
        formatter.includesUnit = true
        return formatter.string(fromByteCount: Int64(clamping: bytes))
    }
}

extension JobSnapshot: @retroactive Identifiable {}
extension HistoryEntryDto: @retroactive Identifiable {}

extension BrowserInfo: @retroactive Identifiable {
    public var id: BrowserKind { kind }
}

extension JobSnapshot {
    var primaryFileName: String? {
        guard let first = outputFiles.first, !first.isEmpty else { return nil }
        return URL(fileURLWithPath: first).lastPathComponent
    }

    var displayTitle: String {
        if let title, !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return title
        }
        if state.isActive, let itemLabel {
            return itemLabel
        }
        if let fileName = primaryFileName, !fileName.isEmpty {
            return fileName
        }
        return url
    }

    var isActiveOrQueued: Bool {
        state.isActive || state == .queued
    }

    var isSafariFullDiskAccessHint: Bool {
        guard let errorHint else { return false }
        return errorHint.localizedCaseInsensitiveContains("Full Disk Access")
    }

    var isFirefoxCookieRecoverySuggested: Bool {
        guard !firefoxCookiesUnavailable, let errorHint else { return false }
        return errorHint.localizedCaseInsensitiveContains("Firefox")
    }

    var firefoxCookiesUnavailable: Bool {
        state == .failed && error == "Firefox cookies are unavailable."
    }

    var itemLabel: String? {
        guard let index = playlistIndex, index > 0 else { return nil }
        if let count = playlistCount, count >= index {
            return count > 1 ? "Item \(index) of \(count)" : nil
        }
        return "Item \(index)"
    }

    /// Each playlist entry gets the same share of the bar. Keep that share
    /// visible while the file is processed and the next entry is prepared.
    var displayPercent: Double? {
        if state == .completed { return 100 }
        if state == .queued { return nil }
        let itemPercent = percent.map { min(max(Double($0), 0), 100) }
        guard let index = playlistIndex, let count = playlistCount,
              count > 1, index > 0, index <= count else {
            return state == .preparing || state == .processing ? nil : itemPercent
        }
        let current = state == .processing ? 100 : itemPercent
        guard index > 1 || current != nil else { return nil }
        let overall = (Double(index - 1) * 100 + (current ?? 0)) / Double(count)
        return min(overall, 99.9)
    }

    var rowStatusSummary: String {
        if state.isActive, let itemLabel {
            return displayPercent.map { "\(itemLabel) · \(Int($0))%" } ?? itemLabel
        }
        if state == .downloading, let displayPercent {
            return String(format: "Downloading %.0f%%", displayPercent)
        }
        return state.quietStatusLabel
    }
}

extension HistoryEntryDto {
    var primaryFileName: String? {
        guard let first = outputFiles.first, !first.isEmpty else { return nil }
        return URL(fileURLWithPath: first).lastPathComponent
    }

    var displayTitle: String {
        if let title, !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return title
        }
        if let fileName = primaryFileName, !fileName.isEmpty {
            return fileName
        }
        return url
    }
}
