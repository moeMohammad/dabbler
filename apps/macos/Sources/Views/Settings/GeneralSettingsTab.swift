import DownloaderCore
import SwiftUI

struct GeneralSettingsTab: View {
    @Bindable var store: DownloaderStore
    @FocusState private var isOutputDirFocused: Bool

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        Form {
            Section("Storage & Appearance") {
                HStack(spacing: 8) {
                    TextField("Default Output Folder", text: $store.outputDirInput)
                        .textFieldStyle(.roundedBorder)
                        .focused($isOutputDirFocused)
                        .onSubmit {
                            store.commitOutputDir(store.outputDirInput)
                        }

                    Button("Browse…") {
                        store.chooseOutputFolder()
                    }
                }

                Picker("Appearance", selection: store.settingBinding(\.theme)) {
                    ForEach(ThemePreference.allChoices, id: \.self) { theme in
                        Text(theme.displayName).tag(theme)
                    }
                }
                .pickerStyle(.segmented)
            }

            Section("Download Defaults") {
                Picker("Default YouTube Format", selection: store.settingBinding(\.defaultYoutubeMode) { store.youtubeMode = $0 }) {
                    Text(YouTubeMode.video.settingsDisplayName).tag(YouTubeMode.video)
                    Text(YouTubeMode.audioMp3.settingsDisplayName).tag(YouTubeMode.audioMp3)
                }

                Picker("Default Resolution", selection: store.settingBinding(\.defaultYoutubeResolution) { store.youtubeResolution = $0 }) {
                    ForEach(VideoResolution.allChoices, id: \.self) { resolution in
                        Text(resolution.displayName).tag(resolution)
                    }
                }

                Toggle("Enable Firefox cookies by default", isOn: store.settingBinding(\.defaultUseFirefoxCookies))
                Toggle("Auto-switch tab when pasting a YouTube or Instagram link", isOn: store.settingBinding(\.autoDetectUrlTarget))
            }

            Section {
                Picker("Max Concurrent Downloads", selection: store.settingBinding(\.maxConcurrentDownloads)) {
                    Text("1 (Recommended)").tag(UInt8(1))
                    Text("2").tag(UInt8(2))
                    Text("3").tag(UInt8(3))
                }

                Toggle("Allow system PATH fallback for tools", isOn: store.settingBinding(\.allowSystemBinaries))
            } header: {
                Text("Queue & Runtime")
            } footer: {
                Text("Keeping concurrency at 1 minimizes rate-limiting from YouTube and Instagram.")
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
        .onChange(of: isOutputDirFocused) { wasFocused, isNowFocused in
            if wasFocused && !isNowFocused {
                let trimmed = store.outputDirInput.trimmingCharacters(in: .whitespacesAndNewlines)
                if trimmed != store.settings.outputDir && !trimmed.isEmpty {
                    store.commitOutputDir(trimmed)
                }
            }
        }
    }
}
