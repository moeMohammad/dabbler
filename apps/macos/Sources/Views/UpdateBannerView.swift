import DownloaderCore
import SwiftUI

/// App self-update banner shown above the hero card (docs/specs/APP_UPDATES.md §5).
/// Renders nothing when `DownloaderStore.visibleAppUpdateBannerState` is `nil`.
struct UpdateBannerView: View {
    @Bindable var store: DownloaderStore

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        if let state = store.visibleAppUpdateBannerState, let info = state.updateInfo {
            banner(state: state, info: info, palette: palette)
        }
    }

    // MARK: - Layout

    private func banner(state: AppUpdateState, info: AppUpdateInfo, palette: StudioPalette) -> some View {
        let isFailure = isFailed(state)

        // One slim row (message · compact actions · ✕); a thin bar only while downloading.
        return VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .center, spacing: 8) {
                leadingIcon(for: state, palette: palette)

                Text(state.bannerMessage ?? "")
                    .font(.system(size: 12.5, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(isFailure ? palette.danger : palette.textPrimary)
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .help(state.bannerTooltip ?? "")

                Spacer(minLength: 6)

                actionRow(state: state, info: info, palette: palette)

                if showsDismissButton(for: state) {
                    Button {
                        store.dismissAppUpdateBanner()
                    } label: {
                        Image(systemName: "xmark")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette, size: 20))
                    .help("Hide until next launch")
                    .accessibilityLabel("Dismiss update banner")
                    .disabled(store.isInstallingAppUpdate)
                }
            }

            if case .downloading = state {
                if let fraction = state.downloadFraction {
                    ProgressView(value: fraction)
                        .progressViewStyle(.linear)
                        .controlSize(.mini)
                        .tint(palette.accentPrimary)
                        .accessibilityLabel("Update download progress")
                } else {
                    ProgressView()
                        .progressViewStyle(.linear)
                        .controlSize(.mini)
                        .tint(palette.accentPrimary)
                        .accessibilityLabel("Update download progress")
                }
            }

            if let actionError = store.appUpdateActionError {
                Text(actionError)
                    .font(.system(size: 12))
                    .foregroundStyle(palette.danger)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.leading, 12)
        .padding(.trailing, 6)
        .padding(.vertical, 6)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(isFailure ? palette.dangerBg : palette.surfaceControl)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .strokeBorder(palette.borderHairline, lineWidth: 1)
        )
        .accessibilityElement(children: .contain)
        .accessibilityLabel("App update")
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.appUpdateActionError)
    }

    @ViewBuilder
    private func leadingIcon(for state: AppUpdateState, palette: StudioPalette) -> some View {
        switch state {
        case .installing:
            ProgressView()
                .controlSize(.small)
                .accessibilityLabel("Installing")
        case .failed:
            Image(systemName: "exclamationmark.triangle")
                .font(.system(size: 13))
                .foregroundStyle(palette.danger)
                .accessibilityHidden(true)
        case .readyToInstall:
            Image(systemName: "checkmark.circle")
                .font(.system(size: 13))
                .foregroundStyle(palette.success)
                .accessibilityHidden(true)
        default:
            Image(systemName: "arrow.down.circle")
                .font(.system(size: 13))
                .foregroundStyle(palette.accentPrimary)
                .accessibilityHidden(true)
        }
    }

    // MARK: - Actions per State

    @ViewBuilder
    private func actionRow(state: AppUpdateState, info: AppUpdateInfo, palette: StudioPalette) -> some View {
        switch state {
        case .available:
            HStack(spacing: 4) {
                if info.canAutoInstall {
                    Button("Update") {
                        store.downloadAppUpdate()
                    }
                    .buttonStyle(QuietPrimaryButtonStyle(palette: palette, reduceMotion: reduceMotion, isCompact: true))

                    Button("Release notes") {
                        store.openAppUpdateReleasePage()
                    }
                    .buttonStyle(QuietTextButtonStyle(palette: palette, tint: palette.accentPrimary))
                    .help(info.releaseUrl)
                } else {
                    Button("Download") {
                        store.openAppUpdateReleasePage()
                    }
                    .buttonStyle(QuietPrimaryButtonStyle(palette: palette, reduceMotion: reduceMotion, isCompact: true))
                    .help(info.releaseUrl)
                }

                Button("Skip") {
                    store.skipAppUpdateVersion()
                }
                .buttonStyle(QuietTextButtonStyle(palette: palette))
            }

        case .readyToInstall:
            HStack(spacing: 4) {
                Button {
                    _ = store.installAppUpdate()
                } label: {
                    HStack(spacing: 6) {
                        if store.isInstallingAppUpdate {
                            ProgressView()
                                .controlSize(.mini)
                        }
                        Text("Restart to update")
                    }
                }
                .buttonStyle(QuietPrimaryButtonStyle(palette: palette, reduceMotion: reduceMotion, isCompact: true))
                .disabled(store.isInstallingAppUpdate)
            }

        case .failed:
            HStack(spacing: 4) {
                if info.canAutoInstall {
                    Button("Retry") {
                        store.downloadAppUpdate()
                    }
                    .buttonStyle(QuietPrimaryButtonStyle(palette: palette, reduceMotion: reduceMotion, isCompact: true))
                }

                Button("Download") {
                    store.openAppUpdateReleasePage()
                }
                .buttonStyle(QuietTextButtonStyle(palette: palette, tint: palette.accentPrimary))
                .help(info.releaseUrl)
            }

        case .downloading, .installing, .idle, .checking, .upToDate:
            EmptyView()
        }
    }

    // MARK: - Helpers

    private func isFailed(_ state: AppUpdateState) -> Bool {
        if case .failed = state { return true }
        return false
    }

    private func showsDismissButton(for state: AppUpdateState) -> Bool {
        switch state {
        case .available, .readyToInstall, .failed:
            return true
        case .downloading, .installing, .idle, .checking, .upToDate:
            return false
        }
    }
}
