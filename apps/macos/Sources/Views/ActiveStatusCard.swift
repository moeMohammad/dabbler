import DownloaderCore
import SwiftUI

struct ActiveStatusCard: View {
    @Bindable var store: DownloaderStore

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)

        Group {
            if let job = store.statusCardJob {
                activeTransferSection(job: job, palette: palette)
            } else {
                idleStatusSection(palette: palette)
            }
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.statusCardJob?.id)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.statusCardJob?.state)
    }

    // MARK: - Idle State

    private func idleStatusSection(palette: StudioPalette) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("Ready · Drop a link or press ⌘⇧V to paste")
                .font(.system(size: 13, weight: .regular))
                .foregroundStyle(palette.textSecondary)

            Text("Saving to \(DownloaderStore.abbreviatedDisplayPath(store.settings.outputDir))")
                .font(.system(size: 12, weight: .regular))
                .foregroundStyle(palette.textTertiary)
                .lineLimit(1)
                .truncationMode(.middle)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Ready. Drop a link or press Command Shift V to paste. \(store.statusMetaLineText)")
    }

    // MARK: - Active / Terminal State

    private func activeTransferSection(job: JobSnapshot, palette: StudioPalette) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .center, spacing: 10) {
                Text(job.displayTitle)
                    .font(.system(size: 13.5, weight: .medium))
                    .foregroundStyle(palette.textPrimary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .help(job.url)

                Spacer(minLength: 8)

                contextualAction(job: job, palette: palette)
            }

            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(store.heroPercentText)
                    .font(.system(size: 30, weight: .semibold))
                    .monospacedDigit()
                    .tracking(-0.6)
                    .foregroundStyle(percentColor(for: job.state, palette: palette))
                    .accessibilityLabel("Download progress \(store.heroPercentText)")

                Text(phaseSubtitle(for: job))
                    .font(.system(size: 12.5, weight: .regular))
                    .foregroundStyle(palette.textSecondary)
                    .lineLimit(1)
                    .truncationMode(.tail)

                Spacer(minLength: 0)
            }

            FlatProgressBar(
                job: job,
                palette: palette,
                reduceMotion: reduceMotion
            )

            Text(displayMetaLine(for: job))
                .font(.system(size: 12, weight: .regular))
                .monospacedDigit()
                .foregroundStyle(palette.textSecondary)
                .lineLimit(1)
                .truncationMode(.middle)

            if job.state == .failed {
                errorNotice(job: job, palette: palette)
                    .padding(.top, 4)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private func contextualAction(job: JobSnapshot, palette: StudioPalette) -> some View {
        if job.isActiveOrQueued {
            Button("Cancel") {
                store.cancelJob(job.id)
            }
            .buttonStyle(QuietTextButtonStyle(palette: palette))
            .help("Cancel download (⌘.)")
        } else if job.state == .completed {
            Button("Reveal in Finder") {
                store.revealInFinder(paths: job.outputFiles, fallbackDirectory: job.outputDir)
            }
            .buttonStyle(QuietTextButtonStyle(palette: palette, tint: palette.accentPrimary))
            .help("Reveal downloaded file in Finder")
        } else if job.state == .failed || job.state == .cancelled {
            Button("Retry") {
                store.retryJob(job.id)
            }
            .buttonStyle(QuietTextButtonStyle(palette: palette, tint: palette.accentPrimary))
            .help("Retry download")
        }
    }

    private func errorNotice(job: JobSnapshot, palette: StudioPalette) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if let error = job.error, !error.isEmpty {
                Text(error)
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(palette.danger)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }

            if let hint = job.errorHint, !hint.isEmpty {
                Text(hint)
                    .font(.system(size: 12))
                    .foregroundStyle(palette.textSecondary)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }

            HStack(spacing: 12) {
                Button("Retry") {
                    store.retryJob(job.id)
                }
                .buttonStyle(QuietTextButtonStyle(palette: palette, tint: palette.textPrimary))

                if store.canOfferFirefoxCookieRecovery(for: job) {
                    Button("Use Firefox Cookies & Retry") {
                        store.switchToFirefoxCookiesAndRetry(job: job)
                    }
                    .buttonStyle(QuietTextButtonStyle(palette: palette, tint: palette.accentPrimary))
                    .help("Enable Firefox cookies and re-enqueue this download")
                }

                if job.isSafariFullDiskAccessHint {
                    Button("Open Privacy Settings") {
                        store.openFullDiskAccessSettings()
                    }
                    .buttonStyle(QuietTextButtonStyle(palette: palette, tint: palette.accentPrimary))
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(palette.dangerBg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
    }

    private func phaseSubtitle(for job: JobSnapshot) -> String {
        var message = job.statusMessage.isEmpty ? job.state.quietStatusLabel : job.statusMessage
        if let idx = job.playlistIndex, let count = job.playlistCount, count > 1 {
            message += " · Item \(idx) of \(count)"
        }
        return message
    }

    private func displayMetaLine(for job: JobSnapshot) -> String {
        if job.state == .downloading {
            var parts: [String] = []
            if let totalSize = job.totalSize, !totalSize.isEmpty {
                parts.append(totalSize)
            }
            if let speed = job.speed, !speed.isEmpty {
                parts.append(speed)
            }
            if let eta = job.eta, !eta.isEmpty {
                parts.append("ETA \(eta)")
            }
            if !parts.isEmpty {
                return parts.joined(separator: " · ")
            }
        }

        if job.state == .completed, !job.outputFiles.isEmpty {
            let dir = DownloaderStore.abbreviatedDisplayPath(job.outputDir)
            if job.outputFiles.count == 1, let fileName = job.primaryFileName {
                return "Saved \(fileName) to \(dir)"
            }
            return "Saved \(job.outputFiles.count) files to \(dir)"
        }

        return "Saving to \(DownloaderStore.abbreviatedDisplayPath(job.outputDir))"
    }

    private func percentColor(for state: JobState, palette: StudioPalette) -> Color {
        switch state {
        case .completed:
            return palette.success
        case .failed:
            return palette.danger
        case .queued, .cancelled:
            return palette.textSecondary
        case .preparing, .downloading, .processing:
            return palette.textPrimary
        }
    }
}

// MARK: - Flat 4pt Progress Bar (Zero Gradient)

private struct FlatProgressBar: View {
    let job: JobSnapshot
    let palette: StudioPalette
    let reduceMotion: Bool

    @State private var indeterminatePhase: CGFloat = 0

    private var isIndeterminate: Bool {
        switch job.state {
        case .preparing, .processing:
            return true
        case .downloading:
            return job.percent == nil
        case .queued, .completed, .failed, .cancelled:
            return false
        }
    }

    private var fraction: Double {
        switch job.state {
        case .completed:
            return 1.0
        case .queued:
            return 0.0
        case .downloading, .failed, .cancelled:
            let pct = Double(job.percent ?? 0)
            return min(max(pct / 100.0, 0), 1.0)
        case .preparing, .processing:
            return 0.0
        }
    }

    private var fillColor: Color {
        switch job.state {
        case .preparing, .downloading, .processing:
            return palette.accentPrimary
        case .completed:
            return palette.success
        case .failed:
            return palette.danger
        case .queued, .cancelled:
            return palette.textTertiary
        }
    }

    var body: some View {
        GeometryReader { geo in
            let width = max(geo.size.width, 1)

            ZStack(alignment: .leading) {
                RoundedRectangle(cornerRadius: 2, style: .continuous)
                    .fill(palette.borderHairline)

                if isIndeterminate {
                    let barWidth = width * 0.30
                    let travel = max(width - barWidth, 0)
                    RoundedRectangle(cornerRadius: 2, style: .continuous)
                        .fill(fillColor)
                        .frame(width: barWidth)
                        .offset(x: reduceMotion ? travel * 0.5 : travel * indeterminatePhase)
                        .onAppear {
                            guard !reduceMotion else { return }
                            indeterminatePhase = 0
                            withAnimation(.easeInOut(duration: 1.15).repeatForever(autoreverses: true)) {
                                indeterminatePhase = 1
                            }
                        }
                        .onDisappear {
                            indeterminatePhase = 0
                        }
                } else {
                    RoundedRectangle(cornerRadius: 2, style: .continuous)
                        .fill(fillColor)
                        .frame(width: width * fraction)
                        .animation(reduceMotion ? nil : .linear(duration: 0.12), value: fraction)
                }
            }
        }
        .frame(height: 4)
        .accessibilityHidden(true)
    }
}
