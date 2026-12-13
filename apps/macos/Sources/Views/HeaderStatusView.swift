import AppKit
import DownloaderCore
import SwiftUI

struct HeaderStatusView: View {
    @Bindable var store: DownloaderStore
    @Environment(\.openSettings) private var openSettings
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        HStack(spacing: 12) {
            brandBlock
            Spacer(minLength: 8)
            toolReadinessChip
            themeCycleButton
            settingsButton
        }
    }

    private var brandBlock: some View {
        HStack(spacing: 10) {
            Group {
                if let appIcon = NSApp?.applicationIconImage {
                    Image(nsImage: appIcon)
                        .resizable()
                        .interpolation(.high)
                        .aspectRatio(contentMode: .fit)
                        .frame(width: 38, height: 38)
                } else {
                    ZStack {
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .fill(
                                LinearGradient(
                                    colors: [
                                        Color(red: 0.145, green: 0.388, blue: 0.922),
                                        Color(red: 0.114, green: 0.306, blue: 0.847),
                                    ],
                                    startPoint: .top,
                                    endPoint: .bottom
                                )
                            )
                            .frame(width: 34, height: 34)

                        Image(systemName: "arrow.down.to.line.compact")
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(.white)
                    }
                }
            }
            .accessibilityHidden(true)

            VStack(alignment: .leading, spacing: 1) {
                Text("Dabbler")
                    .font(.headline)
                Text("YouTube & Instagram")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }

    private var toolReadinessChip: some View {
        Button {
            store.selectedSettingsTab = .tools
            openSettings()
        } label: {
            HStack(spacing: 6) {
                if store.sidecarStatus.health == .updating {
                    ProgressView()
                        .controlSize(.mini)
                } else {
                    Circle()
                        .fill(dotColor)
                        .frame(width: 8, height: 8)
                }

                Text(store.sidecarStatus.health.chipLabel)
                    .font(.caption.weight(.medium))
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(chipBackground, in: Capsule())
            .overlay(
                Capsule()
                    .strokeBorder(chipBorderColor, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .help(store.sidecarStatus.summaryMessage)
        .accessibilityLabel("\(store.sidecarStatus.health.chipLabel). Open Tools settings.")
    }

    private var themeCycleButton: some View {
        Button {
            store.cycleTheme()
        } label: {
            Image(systemName: store.settings.theme.symbolName)
                .frame(width: 16, height: 16)
        }
        .buttonStyle(.bordered)
        .controlSize(.regular)
        .help("Appearance: \(store.settings.theme.displayName) (click to cycle)")
        .accessibilityLabel("Cycle appearance theme, currently \(store.settings.theme.displayName)")
    }

    private var settingsButton: some View {
        Button {
            store.selectedSettingsTab = .general
            openSettings()
        } label: {
            Image(systemName: "gearshape")
                .frame(width: 16, height: 16)
        }
        .buttonStyle(.bordered)
        .controlSize(.regular)
        .help("Settings (⌘,)")
        .accessibilityLabel("Open Settings")
    }

    private var dotColor: Color {
        switch store.sidecarStatus.health {
        case .checking:
            return .secondary
        case .ready:
            return colorScheme == .dark
                ? Color(red: 0.290, green: 0.871, blue: 0.502) // #4ADE80
                : Color(red: 0.082, green: 0.502, blue: 0.239) // #15803D
        case .updating:
            return .accentColor
        case .degraded:
            return .orange
        case .missing:
            return colorScheme == .dark
                ? Color(red: 0.973, green: 0.443, blue: 0.443) // #F87171
                : Color(red: 0.725, green: 0.110, blue: 0.110) // #B91C1C
        }
    }

    private var chipBackground: Color {
        switch store.sidecarStatus.health {
        case .ready:
            return colorScheme == .dark
                ? Color(red: 0.290, green: 0.871, blue: 0.502).opacity(0.10)
                : Color(red: 0.941, green: 0.992, blue: 0.957) // #F0FDF4
        case .degraded:
            return Color.orange.opacity(colorScheme == .dark ? 0.14 : 0.10)
        case .missing:
            return colorScheme == .dark
                ? Color(red: 0.973, green: 0.443, blue: 0.443).opacity(0.12)
                : Color(red: 0.996, green: 0.949, blue: 0.949) // #FEF2F2
        case .checking, .updating:
            return Color.secondary.opacity(0.10)
        }
    }

    private var chipBorderColor: Color {
        switch store.sidecarStatus.health {
        case .ready:
            return dotColor.opacity(0.30)
        case .degraded, .missing:
            return dotColor.opacity(0.40)
        case .checking, .updating:
            return Color.secondary.opacity(0.22)
        }
    }
}
