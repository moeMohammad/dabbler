import AppKit
import Foundation

@MainActor
enum FinderBridge {
    /// Reveals the saved media files in Finder, falling back to opening `fallbackDirectory`
    /// if none of the committed file paths still exist on disk. Returns `false` if there was nothing to show.
    static func reveal(paths: [String], fallbackDirectory: String) -> Bool {
        let existingURLs = paths
            .map { URL(fileURLWithPath: ($0 as NSString).expandingTildeInPath) }
            .filter { FileManager.default.fileExists(atPath: $0.path) }

        if !existingURLs.isEmpty {
            NSWorkspace.shared.activateFileViewerSelecting(existingURLs)
            return true
        }

        let dirPath = (fallbackDirectory as NSString).expandingTildeInPath
        let dirURL = URL(fileURLWithPath: dirPath, isDirectory: true)
        if FileManager.default.fileExists(atPath: dirURL.path) {
            return NSWorkspace.shared.open(dirURL)
        }
        return false
    }
}
