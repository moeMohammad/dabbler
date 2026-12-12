import AppKit
import Foundation

@MainActor
enum PrivacySettingsLinks {
    static let fullDiskAccessURLString = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"

    @discardableResult
    static func openFullDiskAccess() -> Bool {
        guard let url = URL(string: fullDiskAccessURLString) else { return false }
        return NSWorkspace.shared.open(url)
    }
}
