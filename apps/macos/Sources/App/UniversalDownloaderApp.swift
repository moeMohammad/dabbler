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
        WindowGroup("Dabbler") {
            ContentView(store: store)
                .frame(minWidth: 540, minHeight: 560)
                .onAppear {
                    appDelegate.bind(store: store)
                    store.reapplyAppearance()
                    // Idempotent: first check after ~8 s, then every 12 h (docs/specs/APP_UPDATES.md §4).
                    store.startAutomaticAppUpdateChecks()
                }
                .onOpenURL { url in
                    store.handleDroppedOrOpenedURL(url.absoluteString)
                }
        }
        .defaultSize(width: 700, height: 600)
        .windowToolbarStyle(.unified)
        .commands {
            AppCommands(store: store)
        }

        Settings {
            SettingsView(store: store)
                .onAppear {
                    store.reapplyAppearance()
                }
        }
    }
}
