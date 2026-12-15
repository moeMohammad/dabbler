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
                    TextField("Default Output Folder", text: outputDirBinding)
                        .textFieldStyle(.roundedBorder)
                        .focused($isOutputDirFocused)
                        .onSubmit {
                            store.commitOutputDir(store.outputDirInput)
                        }

                    Button("Browse…") {
                        store.chooseOutputFolder()
                    }
                }

                Picker("Appearance", selection: themeBinding) {
                    ForEach(ThemePreference.allChoices, id: \.self) { theme in
                        Text(theme.displayName).tag(theme)
                    }
                }
                .pickerStyle(.segmented)
            }

            Section("Download Defaults") {
                Picker("Default YouTube Format", selection: defaultModeBinding) {
                    Text(YouTubeMode.video.settingsDisplayName).tag(YouTubeMode.video)
                    Text(YouTubeMode.audioMp3.settingsDisplayName).tag(YouTubeMode.audioMp3)
                }

                Picker("Default Resolution", selection: defaultResolutionBinding) {
                    ForEach(VideoResolution.allChoices, id: \.self) { resolution in
                        Text(resolution.displayName).tag(resolution)
                    }
                }

                Toggle("Enable Firefox cookies by default", isOn: defaultFirefoxBinding)
                Toggle("Auto-switch tab when pasting a YouTube or Instagram link", isOn: autoDetectBinding)
            }

            Section {
                Picker("Max Concurrent Downloads", selection: concurrencyBinding) {
                    Text("1 (Recommended)").tag(UInt8(1))
                    Text("2").tag(UInt8(2))
                    Text("3").tag(UInt8(3))
                }

                Toggle("Allow system PATH fallback for tools", isOn: allowSystemBinariesBinding)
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

    // MARK: - Bindings

    private var outputDirBinding: Binding<String> {
        Binding(
            get: { store.outputDirInput },
            set: { store.outputDirInput = $0 }
        )
    }

    private var themeBinding: Binding<ThemePreference> {
        Binding(
            get: { store.settings.theme },
            set: { newValue in
                var updated = store.settings
                updated.theme = newValue
                store.updateSettings(updated)
            }
        )
    }

    private var defaultModeBinding: Binding<YouTubeMode> {
        Binding(
            get: { store.settings.defaultYoutubeMode },
            set: { newValue in
                var updated = store.settings
                updated.defaultYoutubeMode = newValue
                store.updateSettings(updated)
                store.youtubeMode = newValue
            }
        )
    }

    private var defaultResolutionBinding: Binding<VideoResolution> {
        Binding(
            get: { store.settings.defaultYoutubeResolution },
            set: { newValue in
                var updated = store.settings
                updated.defaultYoutubeResolution = newValue
                store.updateSettings(updated)
                store.youtubeResolution = newValue
            }
        )
    }

    private var defaultFirefoxBinding: Binding<Bool> {
        Binding(
            get: { store.settings.defaultUseFirefoxCookies },
            set: { newValue in
                var updated = store.settings
                updated.defaultUseFirefoxCookies = newValue
                store.updateSettings(updated)
            }
        )
    }

    private var autoDetectBinding: Binding<Bool> {
        Binding(
            get: { store.settings.autoDetectUrlTarget },
            set: { newValue in
                var updated = store.settings
                updated.autoDetectUrlTarget = newValue
                store.updateSettings(updated)
            }
        )
    }

    private var concurrencyBinding: Binding<UInt8> {
        Binding(
            get: { store.settings.maxConcurrentDownloads },
            set: { newValue in
                var updated = store.settings
                updated.maxConcurrentDownloads = newValue
                store.updateSettings(updated)
            }
        )
    }

    private var allowSystemBinariesBinding: Binding<Bool> {
        Binding(
            get: { store.settings.allowSystemBinaries },
            set: { newValue in
                var updated = store.settings
                updated.allowSystemBinaries = newValue
                store.updateSettings(updated)
            }
        )
    }
}
