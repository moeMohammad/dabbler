import DownloaderCore
import SwiftUI

struct HeroDownloadCard: View {
    @Bindable var store: DownloaderStore
    @FocusState private var isURLFieldFocused: Bool
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            sourcePicker
            urlInputSection
            optionsRow
            AdvancedCookiesSection(store: store)

            if let error = store.inlineError {
                inlineErrorBanner(error)
            }

            Divider()
            saveFolderAndCTAFooter
        }
        .padding(18)
        .background(cardBackground, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(Color.primary.opacity(colorScheme == .dark ? 0.12 : 0.08), lineWidth: 1)
        )
        .onChange(of: store.urlFocusTrigger) { _, _ in
            isURLFieldFocused = true
        }
    }

    private var sourcePicker: some View {
        Picker("Source", selection: targetBinding) {
            Label("YouTube", systemImage: DownloadTarget.youTube.symbolName)
                .tag(DownloadTarget.youTube)
            Label("Instagram", systemImage: DownloadTarget.instagram.symbolName)
                .tag(DownloadTarget.instagram)
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .accessibilityLabel("Download source")
    }

    private var urlInputSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(store.selectedTarget.inputPromptLabel)
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .tracking(0.5)

            HStack(spacing: 8) {
                TextField(store.selectedTarget.placeholderURL, text: urlBinding)
                    .textFieldStyle(.roundedBorder)
                    .font(.body)
                    .focused($isURLFieldFocused)
                    .onSubmit {
                        store.submitDownload()
                    }
                    .accessibilityLabel("Media URL")

                if !store.urlInput.isEmpty {
                    Button {
                        store.clearURLInput()
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                    .help("Clear URL")
                    .accessibilityLabel("Clear URL")
                }

                Button("Paste") {
                    store.pasteURLFromClipboard(focusField: true)
                }
                .controlSize(.regular)
                .help("Paste URL from clipboard (⇧⌘V)")
            }
        }
    }

    private var optionsRow: some View {
        HStack(alignment: .top, spacing: 20) {
            if store.selectedTarget == .youTube {
                VStack(alignment: .leading, spacing: 6) {
                    Text("FORMAT")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.secondary)
                        .tracking(0.5)

                    Picker("Format", selection: $store.youtubeMode) {
                        Text(YouTubeMode.video.displayName).tag(YouTubeMode.video)
                        Text(YouTubeMode.audioMp3.displayName).tag(YouTubeMode.audioMp3)
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    .frame(width: 190)
                }

                if store.isResolutionVisible {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("RESOLUTION")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .tracking(0.5)

                        Picker("Resolution", selection: $store.youtubeResolution) {
                            ForEach(VideoResolution.allChoices, id: \.self) { res in
                                Text(res.displayName).tag(res)
                            }
                        }
                        .labelsHidden()
                        .frame(width: 100)
                    }
                }
            }

            VStack(alignment: .leading, spacing: 6) {
                Text("COOKIES")
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .tracking(0.5)

                Toggle("Firefox cookies", isOn: firefoxCookiesBinding)
                    .toggleStyle(.checkbox)
                    .padding(.top, 2)
            }

            Spacer(minLength: 0)
        }
    }

    private func inlineErrorBanner(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(dangerForeground)
            Text(message)
                .font(.callout)
                .foregroundStyle(dangerForeground)
                .textSelection(.enabled)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .background(dangerBackground, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .accessibilityElement(children: .combine)
    }

    private var saveFolderAndCTAFooter: some View {
        HStack(spacing: 10) {
            Image(systemName: "folder")
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)

            TextField("Save folder", text: $store.outputDirInput)
                .textFieldStyle(.roundedBorder)
                .font(.callout)
                .onSubmit {
                    store.commitOutputDir(store.outputDirInput)
                }
                .accessibilityLabel("Output folder path")

            Button("Browse…") {
                store.chooseOutputFolder()
            }
            .help("Choose Output Folder (⌘O)")

            Button {
                store.submitDownload()
            } label: {
                Text(store.primaryButtonTitle)
                    .font(.body.weight(.semibold))
                    .frame(minWidth: 112)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .keyboardShortcut(.return, modifiers: .command)
        }
    }

    private var targetBinding: Binding<DownloadTarget> {
        Binding(
            get: { store.selectedTarget },
            set: { store.selectTarget($0) }
        )
    }

    private var urlBinding: Binding<String> {
        Binding(
            get: { store.urlInput },
            set: { store.updateURLInput($0) }
        )
    }

    private var firefoxCookiesBinding: Binding<Bool> {
        Binding(
            get: { store.useFirefoxCookies },
            set: { store.setUseFirefoxCookies($0) }
        )
    }

    private var cardBackground: Color {
        colorScheme == .dark ? Color(nsColor: .controlBackgroundColor) : Color(nsColor: .windowBackgroundColor)
    }

    private var dangerForeground: Color {
        colorScheme == .dark
            ? Color(red: 0.973, green: 0.443, blue: 0.443) // #F87171
            : Color(red: 0.725, green: 0.110, blue: 0.110) // #B91C1C
    }

    private var dangerBackground: Color {
        colorScheme == .dark
            ? Color(red: 0.973, green: 0.443, blue: 0.443).opacity(0.10)
            : Color(red: 0.996, green: 0.949, blue: 0.949) // #FEF2F2
    }
}
