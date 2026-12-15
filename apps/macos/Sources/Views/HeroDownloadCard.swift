import DownloaderCore
import SwiftUI

struct HeroDownloadCard: View {
    @Bindable var store: DownloaderStore
    var isDropTargeted: Bool = false

    @FocusState private var isURLFieldFocused: Bool
    @FocusState private var isOutputDirFocused: Bool
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        VStack(alignment: .leading, spacing: 18) {
            sourceSegmentedTabs(palette: palette)
            urlInputField(palette: palette)
            inlineOptionsSection(palette: palette)

            if let error = store.inlineError {
                inlineErrorBanner(error, palette: palette)
                    .transition(.opacity)
            }

            actionFooter(palette: palette)
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.selectedTarget)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.isResolutionVisible)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.isAdvancedCookiesExpanded)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.inlineError != nil)
        .onChange(of: store.urlFocusTrigger) { _, _ in
            isURLFieldFocused = true
        }
        .onChange(of: isOutputDirFocused) { wasFocused, isNowFocused in
            if wasFocused && !isNowFocused {
                let trimmed = store.outputDirInput.trimmingCharacters(in: .whitespacesAndNewlines)
                if trimmed != store.settings.outputDir && !trimmed.isEmpty {
                    store.commitOutputDir(trimmed)
                }
            }
        }
    }

    // MARK: - Minimal Segmented Source Tabs

    private func sourceSegmentedTabs(palette: StudioPalette) -> some View {
        HStack(spacing: 2) {
            sourceSegment(.youTube, shortcutHint: "⌘1", palette: palette)
            sourceSegment(.instagram, shortcutHint: "⌘2", palette: palette)
        }
        .padding(3)
        .background(palette.surfaceControl, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .fixedSize()
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Download source")
    }

    private func sourceSegment(
        _ target: DownloadTarget,
        shortcutHint: String,
        palette: StudioPalette
    ) -> some View {
        let isSelected = store.selectedTarget == target

        return Button {
            store.selectTarget(target)
        } label: {
            HStack(spacing: 6) {
                SourceIconView(target: target, size: 13.5)
                    .foregroundStyle(isSelected ? palette.textPrimary : palette.textSecondary)

                Text(target.displayName)
                    .font(.system(size: 13, weight: isSelected ? .medium : .regular))
                    .foregroundStyle(isSelected ? palette.textPrimary : palette.textSecondary)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background {
                if isSelected {
                    RoundedRectangle(cornerRadius: 6, style: .continuous)
                        .fill(palette.surfaceControlActive)
                }
            }
            .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        }
        .buttonStyle(.plain)
        .help("Switch to \(target.displayName) (\(shortcutHint))")
        .accessibilityLabel(target.displayName)
        .accessibilityAddTraits(isSelected ? [.isSelected] : [])
    }

    // MARK: - Calm 44pt URL Input

    private func urlInputField(palette: StudioPalette) -> some View {
        let isHighlighted = isURLFieldFocused || isDropTargeted

        return HStack(spacing: 8) {
            TextField(store.selectedTarget.placeholderURL, text: urlBinding)
                .textFieldStyle(.plain)
                .font(.system(size: 14, weight: .regular))
                .foregroundStyle(palette.textPrimary)
                .focused($isURLFieldFocused)
                .onSubmit {
                    store.submitDownload()
                }
                .accessibilityLabel(store.selectedTarget.inputPromptLabel)

            if !store.urlInput.isEmpty {
                Button {
                    store.clearURLInput()
                } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 11, weight: .medium))
                }
                .buttonStyle(QuietIconButtonStyle(palette: palette, size: 22))
                .help("Clear URL")
                .accessibilityLabel("Clear URL")
            }

            Button("Paste") {
                store.pasteURLFromClipboard(focusField: true)
            }
            .buttonStyle(QuietTextButtonStyle(palette: palette))
            .help("Paste URL from clipboard (⇧⌘V)")
            .accessibilityLabel("Paste URL from clipboard")
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        .frame(height: 44)
        .background(palette.surfaceInput, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .strokeBorder(
                    isHighlighted ? palette.accentPrimary : palette.borderControl,
                    lineWidth: isHighlighted ? 1.5 : 1
                )
        )
    }

    // MARK: - Quiet Inline Options (Zero Uppercase Headings)

    private func inlineOptionsSection(palette: StudioPalette) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            if store.selectedTarget == .youTube {
                HStack(spacing: 10) {
                    flatSegmentedTrack(
                        items: YouTubeMode.allChoices,
                        selection: store.youtubeMode,
                        label: \.displayName,
                        accessibilityPrefix: "Format",
                        palette: palette
                    ) { mode in
                        store.youtubeMode = mode
                    }

                    if store.isResolutionVisible {
                        flatSegmentedTrack(
                            items: VideoResolution.allChoices,
                            selection: store.youtubeResolution,
                            label: \.displayName,
                            accessibilityPrefix: "Resolution",
                            monospacedDigits: true,
                            palette: palette
                        ) { resolution in
                            store.youtubeResolution = resolution
                        }
                        .transition(.opacity)
                    }

                    Spacer(minLength: 0)
                }
            }

            HStack(spacing: 16) {
                Toggle("Firefox cookies", isOn: firefoxCookiesBinding)
                    .toggleStyle(.checkbox)
                    .font(.system(size: 13))
                    .foregroundStyle(palette.textPrimary)
                    .help("Authenticate downloads with your local Firefox session cookies")

                Button {
                    store.isAdvancedCookiesExpanded.toggle()
                } label: {
                    HStack(spacing: 4) {
                        Text("Advanced cookies")
                            .font(.system(size: 12.5, weight: .regular))
                            .foregroundStyle(palette.textSecondary)

                        if let activeOverride = store.activeAdvancedCookieBadge {
                            Text("· \(activeOverride)")
                                .font(.system(size: 12.5, weight: .medium))
                                .foregroundStyle(palette.textPrimary)
                                .lineLimit(1)
                        }

                        Image(systemName: store.isAdvancedCookiesExpanded ? "chevron.down" : "chevron.right")
                            .font(.system(size: 10, weight: .medium))
                            .foregroundStyle(palette.textTertiary)
                    }
                }
                .buttonStyle(QuietTextButtonStyle(palette: palette))
                .accessibilityLabel("Advanced cookies")
                .accessibilityValue(store.isAdvancedCookiesExpanded ? "Expanded" : "Collapsed")

                Spacer(minLength: 0)
            }

            if store.isAdvancedCookiesExpanded {
                AdvancedCookiesSection(store: store)
                    .transition(.opacity)
            }
        }
    }

    private func flatSegmentedTrack<T: Hashable>(
        items: [T],
        selection: T,
        label: KeyPath<T, String>,
        accessibilityPrefix: String,
        monospacedDigits: Bool = false,
        palette: StudioPalette,
        onSelect: @escaping (T) -> Void
    ) -> some View {
        HStack(spacing: 2) {
            ForEach(items, id: \.self) { item in
                let isSelected = selection == item
                Button {
                    onSelect(item)
                } label: {
                    let text = Text(item[keyPath: label])
                        .font(.system(size: 12.5, weight: isSelected ? .medium : .regular))
                        .foregroundStyle(isSelected ? palette.textPrimary : palette.textSecondary)

                    Group {
                        if monospacedDigits {
                            text.monospacedDigit()
                        } else {
                            text
                        }
                    }
                    .padding(.horizontal, 10)
                    .frame(height: 26)
                    .background {
                        if isSelected {
                            RoundedRectangle(cornerRadius: 6, style: .continuous)
                                .fill(palette.surfaceControlActive)
                        }
                    }
                    .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("\(accessibilityPrefix) \(item[keyPath: label])")
                .accessibilityAddTraits(isSelected ? [.isSelected] : [])
            }
        }
        .padding(3)
        .frame(height: 32)
        .background(palette.surfaceControl, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .fixedSize()
    }

    // MARK: - Inline Validation Error

    private func inlineErrorBanner(_ message: String, palette: StudioPalette) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.circle")
                .font(.system(size: 13))
                .foregroundStyle(palette.danger)
            Text(message)
                .font(.system(size: 12.5))
                .foregroundStyle(palette.danger)
                .textSelection(.enabled)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(palette.dangerBg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .accessibilityElement(children: .combine)
    }

    // MARK: - Clean Action Footer

    private func actionFooter(palette: StudioPalette) -> some View {
        HStack(spacing: 12) {
            HStack(spacing: 6) {
                Image(systemName: "folder")
                    .font(.system(size: 12.5))
                    .foregroundStyle(palette.textTertiary)
                    .accessibilityHidden(true)

                TextField("Output folder", text: $store.outputDirInput)
                    .textFieldStyle(.plain)
                    .font(.system(size: 12.5))
                    .foregroundStyle(palette.textSecondary)
                    .focused($isOutputDirFocused)
                    .onSubmit {
                        store.commitOutputDir(store.outputDirInput)
                    }
                    .accessibilityLabel("Output folder path")

                Button("Change…") {
                    store.chooseOutputFolder()
                }
                .buttonStyle(QuietTextButtonStyle(palette: palette))
                .help("Choose Output Folder (⌘O)")
            }
            .padding(.horizontal, isOutputDirFocused ? 8 : 0)
            .frame(height: 32)
            .background(
                isOutputDirFocused ? palette.surfaceInput : .clear,
                in: RoundedRectangle(cornerRadius: 7, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .strokeBorder(isOutputDirFocused ? palette.accentPrimary : .clear, lineWidth: 1.25)
            )

            Button {
                store.submitDownload()
            } label: {
                Text(store.primaryButtonTitle)
                    .lineLimit(1)
            }
            .buttonStyle(QuietPrimaryButtonStyle(palette: palette, reduceMotion: reduceMotion))
            .keyboardShortcut(.return, modifiers: .command)
            .help("\(store.primaryButtonTitle) (⌘↩)")
        }
        .padding(.top, 2)
    }

    // MARK: - Bindings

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
}
