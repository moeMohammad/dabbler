import AppKit
import Foundation
import UniformTypeIdentifiers

@MainActor
enum FolderPicker {
    static func pickOutputDirectory(initialPath: String?) -> String? {
        let panel = NSOpenPanel()
        panel.title = "Choose Download Folder"
        panel.prompt = "Choose"
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false

        if let initialPath, !initialPath.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            let expanded = (initialPath as NSString).expandingTildeInPath
            let url = URL(fileURLWithPath: expanded, isDirectory: true)
            if FileManager.default.fileExists(atPath: url.path) {
                panel.directoryURL = url
            }
        }

        return panel.runModal() == .OK ? panel.url?.path : nil
    }

    static func pickCookieFile(initialPath: String?) -> String? {
        let panel = NSOpenPanel()
        panel.title = "Choose Netscape cookies.txt File"
        panel.prompt = "Select"
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.allowedContentTypes = [.plainText]
        panel.allowsOtherFileTypes = true

        if let initialPath, !initialPath.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            let expanded = (initialPath as NSString).expandingTildeInPath
            let dirURL = URL(fileURLWithPath: expanded).deletingLastPathComponent()
            if FileManager.default.fileExists(atPath: dirURL.path) {
                panel.directoryURL = dirURL
            }
        }

        return panel.runModal() == .OK ? panel.url?.path : nil
    }
}
