import DownloaderCore
import SwiftUI

/// Minimal unified-toolbar chrome pinned to the top-right of the macOS window.
/// Window title `"Dabbler"` is rendered natively via `.navigationTitle("Dabbler")` (no custom
/// `.navigation` toolbar item or in-window logo, avoiding macOS 26/27 Liquid Glass capsule clipping).
struct StudioToolbarContent: ToolbarContent {
    @Bindable var store: DownloaderStore

    var body: some ToolbarContent {
        if store.isToolStatusVisibleInHeader {
            ToolbarItem(placement: .primaryAction) {
                ToolReadinessToolbarButton(store: store)
            }
        }

        ToolbarItemGroup(placement: .primaryAction) {
            ThemeSwitcherToolbarButton(store: store)
            SettingsToolbarButton(store: store)
            DownloadsSidebarToolbarButton(store: store)
        }
    }
}

/// Native toolbar-styled conditional status button so macOS Liquid Glass wraps it cleanly
/// in its own capsule without inner rounded-rectangle corner clipping.
private struct ToolReadinessToolbarButton: View {
    @Bindable var store: DownloaderStore
    @Environment(\.openSettings) private var openSettings
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        let health = store.sidecarStatus.health

        Button {
            store.selectedSettingsTab = .tools
            openSettings()
        } label: {
            HStack(spacing: 6) {
                if health == .updating && !reduceMotion {
                    ProgressView()
                        .controlSize(.mini)
                } else {
                    Circle()
                        .fill(toolIndicatorColor(for: health, palette: palette))
                        .frame(width: 6, height: 6)
                }

                Text(health.quietHeaderLabel)
                    .font(.system(size: 12, weight: health.hasIssue ? .medium : .regular))
                    .foregroundStyle(toolLabelColor(for: health, palette: palette))
            }
            .padding(.horizontal, 4)
            .fixedSize()
        }
        .help(store.sidecarStatus.summaryMessage)
        .accessibilityLabel("\(health.chipLabel). Open Tools settings.")
    }
}

private func toolIndicatorColor(for health: SidecarHealth, palette: StudioPalette) -> Color {
    switch health {
    case .checking:
        return palette.textTertiary
    case .ready:
        return palette.success
    case .updating:
        return palette.accentPrimary
    case .degraded:
        return palette.warning
    case .missing:
        return palette.danger
    }
}

private func toolLabelColor(for health: SidecarHealth, palette: StudioPalette) -> Color {
    switch health {
    case .degraded:
        return palette.warning
    case .missing:
        return palette.danger
    case .checking, .ready, .updating:
        return palette.textSecondary
    }
}

struct ThemeSwitcherToolbarButton: View {
    @Bindable var store: DownloaderStore

    var body: some View {
        Button {
            store.cycleTheme()
        } label: {
            Label("Appearance", systemImage: store.settings.theme.symbolName)
                .labelStyle(.iconOnly)
        }
        .help("Appearance: \(store.settings.theme.displayName) (click to cycle)")
        .accessibilityLabel("Cycle appearance theme, currently \(store.settings.theme.displayName)")
    }
}

struct SettingsToolbarButton: View {
    @Bindable var store: DownloaderStore
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        Button {
            store.selectedSettingsTab = .general
            openSettings()
        } label: {
            Label("Settings", systemImage: "gearshape")
                .labelStyle(.iconOnly)
        }
        .help("Settings (⌘,)")
        .accessibilityLabel("Open Settings")
    }
}

struct DownloadsSidebarToolbarButton: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        Button {
            store.toggleDownloadsSidebar()
        } label: {
            if store.showClosedSidebarActiveBadge {
                HStack(spacing: 4) {
                    Image(systemName: "sidebar.right")
                    Text("\(store.activeAndQueuedCount)")
                        .font(.system(size: 11.5, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(palette.accentPrimary)
                }
                .padding(.horizontal, 2)
                .fixedSize()
            } else if store.isDownloadsSidebarOpen {
                Label("Downloads", systemImage: "sidebar.right")
                    .labelStyle(.iconOnly)
                    .foregroundStyle(palette.accentPrimary)
            } else {
                Label("Downloads", systemImage: "sidebar.right")
                    .labelStyle(.iconOnly)
            }
        }
        .help("Toggle Downloads Sidebar (⌘⇧D)")
        .accessibilityLabel(accessibilityTitle)
        .accessibilityValue(store.isDownloadsSidebarOpen ? "Shown" : "Hidden")
    }

    private var accessibilityTitle: String {
        if store.showClosedSidebarActiveBadge {
            return "Toggle Downloads Sidebar, \(store.activeAndQueuedCount) active"
        }
        return "Toggle Downloads Sidebar"
    }
}
