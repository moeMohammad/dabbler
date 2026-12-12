import DownloaderCore
import SwiftUI

struct AdvancedCookiesSection: View {
    @Bindable var store: DownloaderStore

    var body: some View {
        DisclosureGroup(
            isExpanded: $store.isAdvancedCookiesExpanded
        ) {
            VStack(alignment: .leading, spacing: 10) {
                Picker("Cookie Source", selection: advancedModeBinding) {
                    ForEach(AdvancedCookieMode.allCases) { mode in
                        Text(mode.label).tag(mode)
                    }
                }
                .pickerStyle(.segmented)
                .labelsHidden()

                switch store.advancedCookieMode {
                case .none:
                    Text("Use the Firefox cookies toggle above for the smoothest experience, or pick another browser or a Netscape cookies.txt file here.")
                        .font(.caption)
                        .foregroundStyle(.secondary)

                case .otherBrowser:
                    otherBrowserSection

                case .cookieFile:
                    cookieFileSection
                }
            }
            .padding(.top, 8)
        } label: {
            HStack(spacing: 6) {
                Text("Advanced Cookies (Browser / cookies.txt)")
                    .font(.subheadline.weight(.medium))
                if let activeBadge {
                    Text(activeBadge)
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Color.secondary.opacity(0.12), in: Capsule())
                }
            }
        }
    }

    private var advancedModeBinding: Binding<AdvancedCookieMode> {
        Binding(
            get: { store.advancedCookieMode },
            set: { store.selectAdvancedCookieMode($0) }
        )
    }

    private var browserBinding: Binding<BrowserKind?> {
        Binding(
            get: { store.selectedAlternateBrowser },
            set: { store.selectAlternateBrowser($0) }
        )
    }

    private var activeBadge: String? {
        switch store.advancedCookieMode {
        case .none:
            return nil
        case .otherBrowser:
            guard let selected = store.selectedAlternateBrowser else { return nil }
            return store.alternateBrowsers.first(where: { $0.kind == selected })?.displayName
        case .cookieFile:
            let trimmed = store.cookieFilePath.trimmingCharacters(in: .whitespacesAndNewlines)
            return trimmed.isEmpty ? nil : URL(fileURLWithPath: trimmed).lastPathComponent
        }
    }

    @ViewBuilder
    private var otherBrowserSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            if store.alternateBrowsers.isEmpty {
                Text("No alternate browsers reported.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else {
                HStack(spacing: 10) {
                    Text("Browser")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(.secondary)

                    Picker("Other Browser", selection: browserBinding) {
                        ForEach(store.alternateBrowsers) { browser in
                            HStack {
                                Text(browser.detected ? "\(browser.displayName) (Detected)" : browser.displayName)
                            }
                            .tag(Optional(browser.kind))
                        }
                    }
                    .labelsHidden()
                    .frame(maxWidth: 260)

                    if let selected = store.selectedAlternateBrowser,
                       let info = store.alternateBrowsers.first(where: { $0.kind == selected }),
                       info.detected {
                        Label("Detected", systemImage: "checkmark.circle.fill")
                            .font(.caption)
                            .foregroundStyle(.green)
                    }
                }
            }

            if store.selectedAlternateBrowser == .safari {
                HStack(spacing: 8) {
                    Image(systemName: "lock.shield")
                        .foregroundStyle(.orange)
                    Text("Safari cookies require Full Disk Access for Universal Downloader.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    Button("Open Privacy Settings") {
                        store.openFullDiskAccessSettings()
                    }
                    .buttonStyle(.link)
                    .font(.caption)
                }
            } else if store.selectedAlternateBrowser != nil {
                Text("Chromium browsers may trigger a macOS Keychain access dialog on first use.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }

    private var cookieFileSection: some View {
        HStack(spacing: 8) {
            Image(systemName: "doc.text")
                .foregroundStyle(.secondary)

            Text(store.cookieFilePath.isEmpty ? "No cookies.txt file selected" : store.cookieFilePath)
                .font(.caption)
                .foregroundStyle(store.cookieFilePath.isEmpty ? .secondary : .primary)
                .lineLimit(1)
                .truncationMode(.middle)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 8)
                .padding(.vertical, 5)
                .background(Color.secondary.opacity(0.08), in: RoundedRectangle(cornerRadius: 6, style: .continuous))

            Button("Choose File…") {
                store.chooseCookieFile()
            }
            .controlSize(.small)

            if !store.cookieFilePath.isEmpty {
                Button("Clear") {
                    store.clearCookieFile()
                }
                .controlSize(.small)
            }
        }
    }
}
