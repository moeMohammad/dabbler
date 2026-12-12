import AppKit
import Foundation

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private weak var store: DownloaderStore?

    func bind(store: DownloaderStore) {
        self.store = store
        store.reapplyAppearance()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        store?.reapplyAppearance()
    }

    func applicationWillTerminate(_ notification: Notification) {
        store?.shutdown()
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        guard let first = urls.first else { return }
        store?.handleDroppedOrOpenedURL(first.absoluteString)
    }
}
