import DownloaderCore
import SwiftUI

struct AdvancedCookiesSection: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        HStack(alignment: .top, spacing: 12) {
            Rectangle()
                .fill(palette.borderHairline)
                .frame(width: 2)

            VStack(alignment: .leading, spacing: 10) {
                flatSegmentedTrack(
                    items: AdvancedCookieMode.allCases,
                    selection: store.advancedCookieMode,
                    label: \.label,
                    accessibilityPrefix: "Cookie source",
                    palette: palette,
                    onSelect: store.selectAdvancedCookieMode
                )

                switch store.advancedCookieMode {
                case .none:
                    Text("Use Firefox cookies above for the smoothest experience, or choose another browser or a Netscape cookies.txt file.")
                        .font(.system(size: 12))
                        .foregroundStyle(palette.textSecondary)

                case .otherBrowser:
                    otherBrowserSection(palette: palette)

                case .cookieFile:
                    cookieFileSection(palette: palette)
                }
            }
            .padding(.vertical, 2)
        }
        .padding(.leading, 4)
    }

    private var browserBinding: Binding<BrowserKind?> {
        Binding(
            get: { store.selectedAlternateBrowser },
            set: { store.selectAlternateBrowser($0) }
        )
    }

    @ViewBuilder
    private func otherBrowserSection(palette: StudioPalette) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            if store.alternateBrowsers.isEmpty {
                Text("No alternate browsers reported.")
                    .font(.system(size: 12))
                    .foregroundStyle(palette.textSecondary)
            } else {
                HStack(spacing: 10) {
                    Picker("Other Browser", selection: browserBinding) {
                        ForEach(store.alternateBrowsers) { browser in
                            Text(browser.detected ? "\(browser.displayName) (Detected)" : browser.displayName)
                                .tag(Optional(browser.kind))
                        }
                    }
                    .labelsHidden()
                    .frame(maxWidth: 220)

                    if let selected = store.selectedAlternateBrowser,
                       let info = store.alternateBrowsers.first(where: { $0.kind == selected }),
                       info.detected {
                        Text("Detected")
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(palette.success)
                    }
                }
            }

            if store.selectedAlternateBrowser == .safari {
                HStack(spacing: 6) {
                    Text("Safari cookies require Full Disk Access.")
                        .font(.system(size: 12))
                        .foregroundStyle(palette.textSecondary)
                    Button("Open Privacy Settings") {
                        store.openFullDiskAccessSettings()
                    }
                    .buttonStyle(.link)
                    .font(.system(size: 12))
                }
            } else if store.selectedAlternateBrowser != nil {
                Text("Chromium browsers may prompt for macOS Keychain access on first use.")
                    .font(.system(size: 12))
                    .foregroundStyle(palette.textSecondary)
            }
        }
    }

    private func cookieFileSection(palette: StudioPalette) -> some View {
        HStack(spacing: 8) {
            Text(store.cookieFilePath.isEmpty ? "No cookies.txt file selected" : store.cookieFilePath)
                .font(.system(size: 12, design: store.cookieFilePath.isEmpty ? .default : .monospaced))
                .foregroundStyle(store.cookieFilePath.isEmpty ? palette.textTertiary : palette.textSecondary)
                .lineLimit(1)
                .truncationMode(.middle)
                .frame(maxWidth: .infinity, alignment: .leading)

            Button("Choose…") {
                store.chooseCookieFile()
            }
            .buttonStyle(QuietTextButtonStyle(palette: palette))

            if !store.cookieFilePath.isEmpty {
                Button("Clear") {
                    store.clearCookieFile()
                }
                .buttonStyle(QuietTextButtonStyle(palette: palette))
            }
        }
    }
}
