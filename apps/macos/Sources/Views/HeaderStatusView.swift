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

/// Standalone horizontal header view matching the logo-free native macOS titlebar and utility controls.
struct HeaderStatusView: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        HStack(spacing: 8) {
            Text("Dabbler")
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(palette.textPrimary)
                .fixedSize()

            Spacer(minLength: 12)

            if store.isToolStatusVisibleInHeader {
                ToolReadinessControl(store: store)
            }
            ThemeSwitcherStandaloneButton(store: store)
            SettingsStandaloneButton(store: store)
            DownloadsSidebarStandaloneButton(store: store)
        }
        .padding(.horizontal, 18)
        .frame(height: 44)
        .background(palette.surfacePrimary)
        .overlay(alignment: .bottom) {
            Rectangle()
                .fill(palette.borderHairline)
                .frame(height: 1)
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

/// Standalone quiet borderless tool status indicator used in non-toolbar preview headers.
struct ToolReadinessControl: View {
    @Bindable var store: DownloaderStore
    @Environment(\.openSettings) private var openSettings
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isHovered = false

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        let health = store.sidecarStatus.health
        let fill: Color = {
            if health == .missing { return palette.dangerBg }
            if health == .degraded { return palette.warningBg }
            return isHovered ? palette.surfaceHover : .clear
        }()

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
                    .foregroundStyle(
                        health.hasIssue
                            ? toolLabelColor(for: health, palette: palette)
                            : (isHovered ? palette.textPrimary : palette.textSecondary)
                    )
            }
            .fixedSize()
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(fill, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            isHovered = hovering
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

private struct ThemeSwitcherStandaloneButton: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        Button {
            store.cycleTheme()
        } label: {
            Image(systemName: store.settings.theme.symbolName)
                .font(.system(size: 13, weight: .regular))
        }
        .buttonStyle(QuietIconButtonStyle(palette: palette, tint: palette.textSecondary, size: 28))
        .help("Appearance: \(store.settings.theme.displayName) (click to cycle)")
        .accessibilityLabel("Cycle appearance theme, currently \(store.settings.theme.displayName)")
    }
}

private struct SettingsStandaloneButton: View {
    @Bindable var store: DownloaderStore
    @Environment(\.openSettings) private var openSettings
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        Button {
            store.selectedSettingsTab = .general
            openSettings()
        } label: {
            Image(systemName: "gearshape")
                .font(.system(size: 13, weight: .regular))
        }
        .buttonStyle(QuietIconButtonStyle(palette: palette, tint: palette.textSecondary, size: 28))
        .help("Settings (⌘,)")
        .accessibilityLabel("Open Settings")
    }
}

private struct DownloadsSidebarStandaloneButton: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @State private var isHovered = false

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        let isOpen = store.isDownloadsSidebarOpen

        Button {
            store.toggleDownloadsSidebar()
        } label: {
            HStack(spacing: 4) {
                Image(systemName: "sidebar.right")
                    .font(.system(size: 13, weight: .regular))
                    .foregroundStyle(isOpen ? palette.accentPrimary : (isHovered ? palette.textPrimary : palette.textSecondary))

                if store.showClosedSidebarActiveBadge {
                    Text("\(store.activeAndQueuedCount)")
                        .font(.system(size: 11.5, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(palette.accentPrimary)
                }
            }
            .padding(.horizontal, store.showClosedSidebarActiveBadge ? 7 : 6)
            .frame(height: 28)
            .background(
                RoundedRectangle(cornerRadius: 6, style: .continuous)
                    .fill(isOpen || isHovered ? palette.surfaceHover : .clear)
            )
            .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            isHovered = hovering
        }
        .help("Toggle Downloads Sidebar (⌘⇧D)")
        .accessibilityLabel("Toggle Downloads Sidebar")
    }
}
