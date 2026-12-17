import DownloaderCore
import SwiftUI
import UniformTypeIdentifiers

struct ContentView: View {
    @Bindable var store: DownloaderStore
    @State private var isDropTargeted = false

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private static let inlineSidebarBreakpoint: CGFloat = 820
    private static let maxCenteredContentWidth: CGFloat = 660

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        GeometryReader { geo in
            let useInlineSidebar = geo.size.width >= Self.inlineSidebarBreakpoint

            ZStack(alignment: .bottom) {
                palette.surfacePrimary
                    .ignoresSafeArea()

                if useInlineSidebar {
                    inlineSplitLayout(totalWidth: geo.size.width, palette: palette)
                } else {
                    overlaySidebarLayout(totalWidth: geo.size.width, palette: palette)
                }

                if let toast = store.toastMessage {
                    toastNotice(toast, palette: palette)
                        .padding(.bottom, 16)
                        .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                }
            }
            .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: store.isDownloadsSidebarOpen)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: store.toastMessage)
        }
        .navigationTitle("Dabbler")
        .toolbar {
            StudioToolbarContent(store: store)
        }
        .overlay {
            if isDropTargeted {
                Rectangle()
                    .strokeBorder(palette.accentPrimary, lineWidth: 2)
                    .allowsHitTesting(false)
            }
        }
        .onDrop(of: [.url, .plainText], isTargeted: $isDropTargeted) { providers in
            handleDrop(providers: providers)
        }
        .onExitCommand {
            if store.isDownloadsSidebarOpen {
                store.isDownloadsSidebarOpen = false
            }
        }
    }

    // MARK: - Wide Inline Split (>= 820)

    private func inlineSplitLayout(totalWidth: CGFloat, palette: StudioPalette) -> some View {
        let sidebarWidth = min(350, max(300, floor(totalWidth * 0.36)))

        return HStack(spacing: 0) {
            mainCapturePane(palette: palette)

            if store.isDownloadsSidebarOpen {
                HStack(spacing: 0) {
                    Rectangle()
                        .fill(palette.borderHairline)
                        .frame(width: 1)
                        .ignoresSafeArea(edges: .bottom)

                    QueueHistorySection(store: store, isSidebarMode: true)
                        .frame(width: sidebarWidth)
                        .frame(maxHeight: .infinity, alignment: .top)
                        .background(palette.surfaceSidebar)
                }
                .transition(reduceMotion ? .opacity : .move(edge: .trailing).combined(with: .opacity))
            }
        }
    }

    // MARK: - Compact / Default Overlay Sidebar (< 820)

    private func overlaySidebarLayout(totalWidth: CGFloat, palette: StudioPalette) -> some View {
        let drawerWidth = min(330, max(280, totalWidth - 72))

        return ZStack(alignment: .trailing) {
            mainCapturePane(palette: palette)

            if store.isDownloadsSidebarOpen {
                Color.black
                    .opacity(palette.isDark ? 0.36 : 0.14)
                    .ignoresSafeArea()
                    .contentShape(Rectangle())
                    .onTapGesture {
                        store.isDownloadsSidebarOpen = false
                    }
                    .transition(.opacity)
                    .accessibilityLabel("Close Downloads Sidebar")
                    .accessibilityAddTraits(.isButton)

                HStack(spacing: 0) {
                    Rectangle()
                        .fill(palette.borderHairline)
                        .frame(width: 1)

                    QueueHistorySection(store: store, isSidebarMode: true)
                        .frame(width: drawerWidth)
                        .frame(maxHeight: .infinity, alignment: .top)
                        .background(palette.surfaceSidebar)
                }
                .transition(reduceMotion ? .opacity : .move(edge: .trailing))
            }
        }
    }

    // MARK: - Main Focused Capture Pane

    private func mainCapturePane(palette: StudioPalette) -> some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 24) {
                    if let startupError = store.startupError {
                        startupErrorBanner(startupError, palette: palette)
                    }

                    if store.isAppUpdateBannerVisible {
                        UpdateBannerView(store: store)
                            .transition(.opacity)
                    }

                    HeroDownloadCard(store: store, isDropTargeted: isDropTargeted)

                    Rectangle()
                        .fill(palette.borderHairline)
                        .frame(height: 1)

                    ActiveStatusCard(store: store)
                }
                .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: store.isAppUpdateBannerVisible)
                .padding(.horizontal, 28)
                .padding(.vertical, 24)
                .frame(maxWidth: Self.maxCenteredContentWidth, alignment: .leading)
                .frame(maxWidth: .infinity, alignment: .center)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)

            Rectangle()
                .fill(palette.borderHairline)
                .frame(height: 1)

            ActivityLogDisclosure(store: store)
                .padding(.horizontal, 28)
                .frame(maxWidth: Self.maxCenteredContentWidth, alignment: .leading)
                .frame(maxWidth: .infinity, alignment: .center)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(palette.surfacePrimary)
    }

    // MARK: - Quiet Toast & Startup Banner

    private func toastNotice(_ message: String, palette: StudioPalette) -> some View {
        Text(message)
            .font(.system(size: 12.5, weight: .medium))
            .foregroundStyle(palette.ctaFg)
            .padding(.horizontal, 14)
            .padding(.vertical, 7)
            .background(palette.ctaBg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            .accessibilityLabel(message)
    }

    private func startupErrorBanner(_ message: String, palette: StudioPalette) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle")
                .font(.system(size: 13))
                .foregroundStyle(palette.danger)
            Text("Core failed to initialize: \(message)")
                .font(.system(size: 12.5))
                .foregroundStyle(palette.danger)
                .textSelection(.enabled)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(palette.dangerBg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
    }

    // MARK: - Drag & Drop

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
