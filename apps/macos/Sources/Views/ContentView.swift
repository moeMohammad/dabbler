import SwiftUI
import UniformTypeIdentifiers

struct ContentView: View {
    @Bindable var store: DownloaderStore
    @State private var isDropTargeted = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack(alignment: .bottom) {
            ScrollView {
                VStack(spacing: 16) {
                    HeaderStatusView(store: store)

                    if let startupError = store.startupError {
                        startupErrorBanner(startupError)
                    }

                    HeroDownloadCard(store: store)
                    ActiveStatusCard(store: store)
                    QueueHistorySection(store: store)
                    ActivityLogDisclosure(store: store)
                }
                .frame(maxWidth: 820)
                .padding(.horizontal, 20)
                .padding(.vertical, 18)
                .frame(maxWidth: .infinity)
            }
            .background(Color(nsColor: .underPageBackgroundColor))

            if let toast = store.toastMessage {
                Text(toast)
                    .font(.callout.weight(.medium))
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .background(.regularMaterial, in: Capsule())
                    .overlay(
                        Capsule()
                            .strokeBorder(Color.primary.opacity(0.12), lineWidth: 1)
                    )
                    .shadow(radius: 6, y: 2)
                    .padding(.bottom, 16)
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                    .accessibilityLabel(toast)
            }
        }
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.2), value: store.toastMessage)
        .overlay {
            if isDropTargeted {
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .strokeBorder(style: StrokeStyle(lineWidth: 2.5, dash: [8, 6]))
                    .foregroundStyle(Color.accentColor)
                    .padding(10)
                    .allowsHitTesting(false)
            }
        }
        .onDrop(of: [.url, .plainText], isTargeted: $isDropTargeted) { providers in
            handleDrop(providers: providers)
        }
    }

    private func startupErrorBanner(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.octagon.fill")
                .foregroundStyle(.red)
            Text("Core failed to initialize: \(message)")
                .font(.callout)
                .foregroundStyle(.red)
            Spacer()
        }
        .padding(12)
        .background(Color.red.opacity(0.10), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }

    private func handleDrop(providers: [NSItemProvider]) -> Bool {
        if let urlProvider = providers.first(where: { $0.canLoadObject(ofClass: URL.self) }) {
            _ = urlProvider.loadObject(ofClass: URL.self) { url, _ in
                guard let urlString = url?.absoluteString else { return }
                Task { @MainActor in
                    store.handleDroppedOrOpenedURL(urlString)
                }
            }
            return true
        }

        if let textProvider = providers.first(where: { $0.canLoadObject(ofClass: String.self) }) {
            _ = textProvider.loadObject(ofClass: String.self) { text, _ in
                guard let text else { return }
                Task { @MainActor in
                    store.handleDroppedOrOpenedURL(text)
                }
            }
            return true
        }

        return false
    }
}
