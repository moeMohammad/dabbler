import DownloaderCore
import SwiftUI

struct ToolsSettingsTab: View {
    @Bindable var store: DownloaderStore

    var body: some View {
        Form {
            Section("Managed Sidecar Status") {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(store.sidecarStatus.health.chipLabel)
                            .font(.headline)
                        Text(store.sidecarStatus.summaryMessage)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }

                    Spacer()

                    Button("Refresh") {
                        store.refreshSidecars()
                    }
                    .controlSize(.small)
                }

                toolRow(store.sidecarStatus.ytDlp)
                toolRow(store.sidecarStatus.ffmpeg)
                toolRow(store.sidecarStatus.deno)
            }

            Section("yt-dlp Self-Update") {
                HStack {
                    Button {
                        store.triggerYtDlpUpdate()
                    } label: {
                        HStack(spacing: 6) {
                            if store.isUpdatingYtDlp {
                                ProgressView()
                                    .controlSize(.small)
                            }
                            Text(store.isUpdatingYtDlp ? "Updating yt-dlp…" : "Check for yt-dlp Updates")
                        }
                    }
                    .disabled(store.isUpdatingYtDlp)

                    Spacer()
                }

                Toggle("Check for yt-dlp updates automatically", isOn: autoCheckUpdatesBinding)
            }

            if let error = store.settingsError {
                Section {
                    Label(error, systemImage: "exclamationmark.triangle.fill")
                        .foregroundStyle(.red)
                }
            }
        }
        .formStyle(.grouped)
        .padding(.vertical, 4)
    }

    private func toolRow(_ tool: ToolVersionInfo) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Label(
                    tool.name,
                    systemImage: tool.available ? "checkmark.circle.fill" : "exclamationmark.triangle.fill"
                )
                .foregroundStyle(tool.available ? Color.primary : Color.orange)
                .font(.callout.weight(.semibold))

                if tool.isUserUpdated {
                    Text("User-updated")
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Color.secondary.opacity(0.12), in: Capsule())
                }

                Spacer()

                Text(tool.version ?? (tool.available ? "Installed" : "Missing"))
                    .font(.caption)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }

            if let path = tool.resolvedPath, !path.isEmpty {
                Text(path)
                    .font(.caption2.monospaced())
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .textSelection(.enabled)
            }
        }
        .padding(.vertical, 2)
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
