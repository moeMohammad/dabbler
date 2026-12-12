import DownloaderCore
import SwiftUI

struct ActiveStatusCard: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let job = store.statusCardJob

        VStack(alignment: .leading, spacing: 12) {
            headerRow(job: job)
            heroPercentRow(job: job)
            progressBar(job: job)
            metaLine(job: job)

            if let job, job.state == .failed {
                errorCallout(job: job)
            }
        }
        .padding(18)
        .background(cardBackground, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(Color.primary.opacity(colorScheme == .dark ? 0.12 : 0.08), lineWidth: 1)
        )
    }

    private func headerRow(job: JobSnapshot?) -> some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Status")
                    .font(.headline)
                Text(phaseLabel(for: job))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
            }

            Spacer(minLength: 8)

            if let job {
                if job.state.isActive || job.state == .queued {
                    Button("Cancel") {
                        store.cancelJob(job.id)
                    }
                    .controlSize(.small)
                    .help("Cancel download (⌘.)")
                } else if job.state == .completed {
                    Button {
                        store.revealInFinder(paths: job.outputFiles, fallbackDirectory: job.outputDir)
                    } label: {
                        Label("Reveal in Finder", systemImage: "folder")
                    }
                    .controlSize(.small)
                }
            }

            statePill(for: job?.state)
        }
    }

    private func heroPercentRow(job: JobSnapshot?) -> some View {
        let text = percentageText(for: job)
        let isIdle = job == nil

        return Text(text)
            .font(.system(size: isIdle ? 32 : 44, weight: .semibold, design: .rounded))
            .monospacedDigit()
            .foregroundStyle(isIdle ? .secondary : .primary)
            .accessibilityLabel("Download progress \(text)")
    }

    @ViewBuilder
    private func progressBar(job: JobSnapshot?) -> some View {
        if let job {
            switch job.state {
            case .preparing, .processing:
                ProgressView()
                    .progressViewStyle(.linear)
            case .downloading:
                if let percent = job.percent {
                    ProgressView(value: Double(min(max(percent, 0), 100)), total: 100)
                        .progressViewStyle(.linear)
                } else {
                    ProgressView()
                        .progressViewStyle(.linear)
                }
            case .completed:
                ProgressView(value: 100, total: 100)
                    .progressViewStyle(.linear)
                    .tint(successForeground)
            case .queued:
                ProgressView(value: 0, total: 100)
                    .progressViewStyle(.linear)
            case .failed:
                ProgressView(value: Double(min(max(job.percent ?? 0, 0), 100)), total: 100)
                    .progressViewStyle(.linear)
                    .tint(dangerForeground)
            case .cancelled:
                ProgressView(value: Double(min(max(job.percent ?? 0, 0), 100)), total: 100)
                    .progressViewStyle(.linear)
                    .tint(.secondary)
            }
        } else {
            ProgressView(value: 0, total: 100)
                .progressViewStyle(.linear)
        }
    }

    private func metaLine(job: JobSnapshot?) -> some View {
        Text(metaText(for: job))
            .font(.caption)
            .foregroundStyle(.secondary)
            .monospacedDigit()
            .lineLimit(1)
            .truncationMode(.middle)
    }

    private func errorCallout(job: JobSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if let error = job.error, !error.isEmpty {
                Label(error, systemImage: "xmark.octagon.fill")
                    .font(.callout.weight(.medium))
                    .foregroundStyle(dangerForeground)
                    .textSelection(.enabled)
            }

            if let hint = job.errorHint, !hint.isEmpty {
                Text(hint)
                    .font(.callout)
                    .foregroundStyle(.primary)
                    .textSelection(.enabled)
            }

            HStack(spacing: 10) {
                Button("Retry") {
                    store.retryJob(job.id)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)

                if job.isSafariFullDiskAccessHint {
                    Button("Open Privacy Settings") {
                        store.openFullDiskAccessSettings()
                    }
                    .controlSize(.small)
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(dangerBackground, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(dangerForeground.opacity(0.25), lineWidth: 1)
        )
    }

    private func statePill(for state: JobState?) -> some View {
        let label = state?.pillLabel ?? "Idle"
        let fg: Color
        let bg: Color

        switch state {
        case nil:
            fg = .secondary
            bg = Color.secondary.opacity(0.12)
        case .queued:
            fg = .secondary
            bg = Color.secondary.opacity(0.14)
        case .preparing, .downloading, .processing:
            fg = .accentColor
            bg = Color.accentColor.opacity(0.14)
        case .completed:
            fg = successForeground
            bg = successBackground
        case .failed:
            fg = dangerForeground
            bg = dangerBackground
        case .cancelled:
            fg = .secondary
            bg = Color.secondary.opacity(0.14)
        }

        return Text(label)
            .font(.caption.weight(.semibold))
            .foregroundStyle(fg)
            .padding(.horizontal, 10)
            .padding(.vertical, 4)
            .background(bg, in: Capsule())
    }

    private func phaseLabel(for job: JobSnapshot?) -> String {
        guard let job else { return "Ready when you are." }
        var message = job.statusMessage.isEmpty ? job.state.pillLabel : job.statusMessage
        if let idx = job.playlistIndex, let count = job.playlistCount, count > 1 {
            message += " (Item \(idx) of \(count))"
        }
        return message
    }

    private func percentageText(for job: JobSnapshot?) -> String {
        guard let job else { return "—" }
        switch job.state {
        case .completed:
            return "100%"
        case .preparing, .processing:
            return "…"
        case .downloading:
            if let percent = job.percent {
                return String(format: "%.1f%%", min(max(percent, 0), 100))
            }
            return "…"
        case .queued:
            return "—"
        case .failed, .cancelled:
            if let percent = job.percent {
                return String(format: "%.1f%%", min(max(percent, 0), 100))
            }
            return "—"
        }
    }

    private func metaText(for job: JobSnapshot?) -> String {
        guard let job else {
            return "Saving to \(store.settings.outputDir)"
        }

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
            if let idx = job.playlistIndex, let count = job.playlistCount, count > 1 {
                parts.append("Item \(idx) of \(count)")
            }
            if !parts.isEmpty {
                return parts.joined(separator: " · ")
            }
        }

        if job.state == .completed, !job.outputFiles.isEmpty {
            if job.outputFiles.count == 1, let first = job.outputFiles.first {
                return "Saved \(URL(fileURLWithPath: first).lastPathComponent) to \(job.outputDir)"
            }
            return "Saved \(job.outputFiles.count) files to \(job.outputDir)"
        }

        return "Saving to \(job.outputDir)"
    }

    private var cardBackground: Color {
        colorScheme == .dark ? Color(nsColor: .controlBackgroundColor) : Color(nsColor: .windowBackgroundColor)
    }

    private var successForeground: Color {
        colorScheme == .dark
            ? Color(red: 0.290, green: 0.871, blue: 0.502)
            : Color(red: 0.082, green: 0.502, blue: 0.239)
    }

    private var successBackground: Color {
        colorScheme == .dark
            ? Color(red: 0.290, green: 0.871, blue: 0.502).opacity(0.10)
            : Color(red: 0.941, green: 0.992, blue: 0.957)
    }

    private var dangerForeground: Color {
        colorScheme == .dark
            ? Color(red: 0.973, green: 0.443, blue: 0.443)
            : Color(red: 0.725, green: 0.110, blue: 0.110)
    }

    private var dangerBackground: Color {
        colorScheme == .dark
            ? Color(red: 0.973, green: 0.443, blue: 0.443).opacity(0.10)
            : Color(red: 0.996, green: 0.949, blue: 0.949)
    }
}
