import DownloaderCore
import SwiftUI

struct ToolsSettingsTab: View {
    @Bindable var store: DownloaderStore

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        Form {
            Section {
                summaryRow(palette: palette)
            }

            Section("Managed Sidecars") {
                toolRow(store.sidecarStatus.ytDlp, displayTitle: "yt-dlp", palette: palette)
                toolRow(store.sidecarStatus.ffmpeg, displayTitle: "FFmpeg / FFprobe", palette: palette)
                toolRow(store.sidecarStatus.deno, displayTitle: "Deno (YouTube EJS)", palette: palette)
            }

            Section {
                Toggle("Check for Dabbler updates automatically", isOn: autoCheckAppUpdatesBinding)
                appVersionRow(palette: palette)
            } header: {
                Text("App Updates")
            } footer: {
                Text("Updates come from the official GitHub Releases and are verified against SHA-256 checksums before installing.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }

            Section {
                Toggle("Check for yt-dlp updates automatically", isOn: autoCheckUpdatesBinding)
            } header: {
                Text("Updates")
            } footer: {
                Text("Managed yt-dlp updates are verified against official SHA-256 checksums before activation.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }

            if let error = store.settingsError {
                Section {
                    Label(error, systemImage: "exclamationmark.circle")
                        .foregroundStyle(palette.danger)
                }
            }
        }
        .formStyle(.grouped)
        .padding(.vertical, 4)
    }

    // MARK: - Summary Row

    private func summaryRow(palette: StudioPalette) -> some View {
        let health = store.sidecarStatus.health
        let dotColor: Color = {
            switch health {
            case .ready: return palette.success
            case .updating: return palette.accentPrimary
            case .degraded: return palette.warning
            case .missing: return palette.danger
            case .checking: return palette.textTertiary
            }
        }()

        return HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    if (health == .updating || health == .checking) && !reduceMotion {
                        ProgressView()
                            .controlSize(.mini)
                    } else {
                        Circle()
                            .fill(dotColor)
                            .frame(width: 7, height: 7)
                    }

                    Text(health.chipLabel)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(palette.textPrimary)
                }

                Text(store.sidecarStatus.summaryMessage)
                    .font(.system(size: 12))
                    .foregroundStyle(palette.textSecondary)
            }

            Spacer(minLength: 8)

            Button("Refresh") {
                store.refreshSidecars()
            }
            .controlSize(.small)

            Button {
                store.triggerYtDlpUpdate()
            } label: {
                HStack(spacing: 5) {
                    if store.isUpdatingYtDlp {
                        ProgressView()
                            .controlSize(.mini)
                    }
                    Text(store.isUpdatingYtDlp ? "Updating…" : "Check for yt-dlp Updates")
                }
            }
            .controlSize(.small)
            .disabled(store.isUpdatingYtDlp)
        }
        .padding(.vertical, 2)
    }

    // MARK: - App Updates Row

    private func appVersionRow(palette: StudioPalette) -> some View {
        let state = store.appUpdateState
        let statusColor: Color = {
            switch state {
            case .failed: return palette.danger
            case .available, .readyToInstall: return palette.accentPrimary
            case .idle, .checking, .upToDate, .downloading, .installing: return palette.textSecondary
            }
        }()
        let isBusy: Bool = {
            switch state {
            case .checking, .downloading, .installing: return true
            case .idle, .upToDate, .available, .readyToInstall, .failed: return false
            }
        }()

        return HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 3) {
                Text("Version \(store.currentAppVersion)")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(palette.textPrimary)
                    .textSelection(.enabled)

                if let status = state.settingsStatusLine {
                    HStack(spacing: 6) {
                        if isBusy && !reduceMotion {
                            ProgressView()
                                .controlSize(.mini)
                        }
                        Text(status)
                            .font(.system(size: 12))
                            .monospacedDigit()
                            .foregroundStyle(statusColor)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }

            Spacer(minLength: 8)

            Button("Check for Updates") {
                store.checkForAppUpdates(userInitiated: true)
            }
            .controlSize(.small)
            .disabled(!store.canCheckForAppUpdates)
        }
        .padding(.vertical, 2)
    }

    // MARK: - Sidecar Row

    private func toolRow(_ tool: ToolVersionInfo, displayTitle: String, palette: StudioPalette) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                Image(systemName: tool.available ? "checkmark.circle" : "exclamationmark.triangle")
                    .font(.system(size: 13))
                    .foregroundStyle(tool.available ? palette.success : palette.warning)

                Text(displayTitle)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(palette.textPrimary)

                if tool.isUserUpdated {
                    Text("Updated")
                        .font(.system(size: 11.5))
                        .foregroundStyle(palette.textSecondary)
                }

                Spacer(minLength: 6)

                Text(tool.version ?? (tool.available ? "Installed" : "Missing"))
                    .font(.system(size: 12, design: .monospaced))
                    .monospacedDigit()
                    .foregroundStyle(tool.available ? palette.textSecondary : palette.warning)
            }

            if let path = tool.resolvedPath, !path.isEmpty {
                Text(path)
                    .font(.system(size: 11, design: .monospaced))
                    .foregroundStyle(palette.textTertiary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .textSelection(.enabled)
                    .padding(.leading, 21)
            }
        }
        .padding(.vertical, 2)
    }

    private var autoCheckAppUpdatesBinding: Binding<Bool> {
        Binding(
            get: { store.settings.autoCheckAppUpdates },
            set: { newValue in
                var updated = store.settings
                updated.autoCheckAppUpdates = newValue
                store.updateSettings(updated)
            }
        )
    }

    private var autoCheckUpdatesBinding: Binding<Bool> {
        Binding(
            get: { store.settings.autoCheckYtDlpUpdates },
            set: { newValue in
                var updated = store.settings
                updated.autoCheckYtDlpUpdates = newValue
                store.updateSettings(updated)
            }
        )
    }
}
