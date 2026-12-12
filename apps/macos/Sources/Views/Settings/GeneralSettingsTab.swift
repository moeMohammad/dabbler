import DownloaderCore
import SwiftUI

struct GeneralSettingsTab: View {
    @Bindable var store: DownloaderStore

    var body: some View {
        Form {
            Section("Storage & Appearance") {
                HStack(spacing: 8) {
                    TextField("Default Output Folder", text: outputDirBinding)
                        .textFieldStyle(.roundedBorder)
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
                    Text(YouTubeMode.video.displayName).tag(YouTubeMode.video)
                    Text(YouTubeMode.audioMp3.displayName).tag(YouTubeMode.audioMp3)
                }

                Picker("Default Resolution", selection: defaultResolutionBinding) {
                    ForEach(VideoResolution.allChoices, id: \.self) { resolution in
                        Text(resolution.displayName).tag(resolution)
                    }
                }

                Toggle("Enable Firefox cookies by default", isOn: defaultFirefoxBinding)
                Toggle("Auto-switch tab when pasting a YouTube or Instagram link", isOn: autoDetectBinding)
            }

            Section("Queue & Advanced") {
                Picker("Max Concurrent Downloads", selection: concurrencyBinding) {
                    Text("1 (Recommended)").tag(UInt8(1))
                    Text("2").tag(UInt8(2))
                    Text("3").tag(UInt8(3))
                }

                Toggle("Allow system PATH fallback for tools", isOn: allowSystemBinariesBinding)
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
