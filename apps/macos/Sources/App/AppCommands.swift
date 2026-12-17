import DownloaderCore
import SwiftUI

struct AppCommands: Commands {
    @Bindable var store: DownloaderStore

    var body: some Commands {
        CommandGroup(after: .appInfo) {
            Button("Check for Updates…") {
                store.checkForAppUpdates(userInitiated: true, reportResultInAlert: true)
            }
            .disabled(!store.canCheckForAppUpdates)
        }

        CommandGroup(after: .newItem) {
            Button("Choose Output Folder…") {
                store.chooseOutputFolder()
            }
            .keyboardShortcut("o", modifiers: .command)
        }

        CommandMenu("Download") {
            Button("Focus URL Field") {
                store.requestURLFocus()
            }
            .keyboardShortcut("l", modifiers: .command)

            Button("Paste & Focus URL") {
                store.pasteURLFromClipboard(focusField: true)
            }
            .keyboardShortcut("v", modifiers: [.command, .shift])

            Divider()

            Button("Switch to YouTube") {
                store.selectTarget(.youTube)
            }
            .keyboardShortcut("1", modifiers: .command)

            Button("Switch to Instagram") {
                store.selectTarget(.instagram)
            }
            .keyboardShortcut("2", modifiers: .command)

            Divider()

            Button("Cancel Active Download") {
                store.cancelActiveJob()
            }
            .keyboardShortcut(".", modifiers: .command)
            .disabled(!store.hasRunningJob && !store.jobs.contains(where: { $0.state == .queued }))

            Divider()

            Button("Check for yt-dlp Updates") {
                store.triggerYtDlpUpdate()
            }
            .disabled(store.isUpdatingYtDlp)
        }

        CommandGroup(after: .toolbar) {
            Button(store.isDownloadsSidebarOpen ? "Hide Downloads Sidebar" : "Show Downloads Sidebar") {
                store.toggleDownloadsSidebar()
            }
            .keyboardShortcut("d", modifiers: [.command, .shift])

            Button(store.isActivityLogExpanded ? "Hide Activity Log" : "Show Activity Log") {
                store.toggleActivityLog()
            }
            .keyboardShortcut("l", modifiers: [.command, .shift])
        }
    }
}
