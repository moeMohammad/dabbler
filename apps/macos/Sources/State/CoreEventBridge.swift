import DownloaderCore
import Foundation

/// Bridges UniFFI background callbacks onto `@MainActor` without blocking Rust worker threads.
/// Buffers any early startup events that arrive before `attach(store:)` completes.
final class CoreEventBridge: DownloaderEventListener, @unchecked Sendable {
    private let lock = NSLock()
    private weak var store: DownloaderStore?
    private var pendingEvents: [DownloaderEvent] = []

    func attach(store: DownloaderStore) {
        let buffered: [DownloaderEvent] = lock.withLock {
            self.store = store
            let events = self.pendingEvents
            self.pendingEvents.removeAll()
            return events
        }

        guard !buffered.isEmpty else { return }
        Task { @MainActor [weak store] in
            guard let store else { return }
            for event in buffered {
                store.handle(event)
            }
        }
    }

    func onEvent(event: DownloaderEvent) {
        let targetStore: DownloaderStore? = lock.withLock {
            if let store {
                return store
            }
            pendingEvents.append(event)
            return nil
        }

        guard let targetStore else { return }
        Task { @MainActor [weak targetStore] in
            targetStore?.handle(event)
        }
    }
}
