import AppKit
import SwiftUI

@main
struct UniversalDownloaderApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @State private var store: DownloaderStore

    init() {
        let isRunningTests = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil
        let initialStore = isRunningTests
            ? DownloaderStore.makeTestHostPlaceholder()
            : DownloaderStore.makeLive()
        _store = State(initialValue: initialStore)
    }

    var body: some Scene {
        WindowGroup("Universal Downloader") {
            ContentView(store: store)
                .frame(minWidth: 540, minHeight: 620)
                .preferredColorScheme(store.preferredColorScheme)
                .onAppear {
                    appDelegate.bind(store: store)
                }
                .onOpenURL { url in
                    store.handleDroppedOrOpenedURL(url.absoluteString)
                }
        }
        .defaultSize(width: 760, height: 720)
        .windowToolbarStyle(.unified)
        .commands {
            AppCommands(store: store)
        }

        Settings {
            SettingsView(store: store)
                .preferredColorScheme(store.preferredColorScheme)
        }
    }
}
