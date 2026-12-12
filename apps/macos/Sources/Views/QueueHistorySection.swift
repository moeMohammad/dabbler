import DownloaderCore
import SwiftUI

struct QueueHistorySection: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let sessionJobs = Array(store.jobs.reversed())
        let recentHistory = store.recentHistoryEntries
        let totalCount = sessionJobs.count + recentHistory.count

        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Queue & Recent (\(totalCount))")
                    .font(.headline)

                Spacer()

                if store.hasFinishedJobs {
                    Button("Clear Done") {
                        store.clearFinishedJobs()
                    }
                    .controlSize(.small)
                }

                if !recentHistory.isEmpty {
                    Button("Clear History") {
                        store.clearHistory()
                    }
                    .controlSize(.small)
                }
            }

            if totalCount == 0 {
                Text("No downloads yet. Paste a YouTube or Instagram link above to get started.")
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.vertical, 6)
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(sessionJobs.enumerated()), id: \.element.id) { index, job in
                        jobRow(job)
                        if index < sessionJobs.count - 1 || !recentHistory.isEmpty {
                            Divider()
                        }
                    }

                    ForEach(Array(recentHistory.enumerated()), id: \.element.id) { index, entry in
                        historyRow(entry)
                        if index < recentHistory.count - 1 {
                            Divider()
                        }
                    }
                }
            }
        }
        .padding(18)
        .background(cardBackground, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(Color.primary.opacity(colorScheme == .dark ? 0.12 : 0.08), lineWidth: 1)
        )
    }

    private func jobRow(_ job: JobSnapshot) -> some View {
        HStack(spacing: 10) {
            Image(systemName: job.target.symbolName)
                .foregroundStyle(.secondary)
                .frame(width: 18)

            VStack(alignment: .leading, spacing: 2) {
                Text(job.displayTitle)
                    .font(.callout.weight(.medium))
                    .lineLimit(1)
                    .truncationMode(.middle)

                HStack(spacing: 6) {
                    formatBadge(job.formatSummary)
                    if job.state == .downloading, let pct = job.percent {
                        Text(String(format: "%.0f%%", min(max(pct, 0), 100)))
                            .font(.caption2)
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                    }
                }
            }

            Spacer(minLength: 8)

            miniStatePill(job.state)

            HStack(spacing: 6) {
                switch job.state {
                case .queued, .preparing, .downloading, .processing:
                    Button("Cancel") {
                        store.cancelJob(job.id)
                    }
                    .controlSize(.small)

                case .completed:
                    Button("Reveal in Finder") {
                        store.revealInFinder(paths: job.outputFiles, fallbackDirectory: job.outputDir)
                    }
                    .controlSize(.small)

                    Button("Copy URL") {
                        store.copyURL(job.url)
                    }
                    .controlSize(.small)

                case .failed, .cancelled:
                    Button("Retry") {
                        store.retryJob(job.id)
                    }
                    .controlSize(.small)

                    Button("Remove") {
                        store.removeJob(job.id)
                    }
                    .controlSize(.small)
                }
            }
        }
        .padding(.vertical, 8)
    }

    private func historyRow(_ entry: HistoryEntryDto) -> some View {
        HStack(spacing: 10) {
            Image(systemName: entry.target.symbolName)
                .foregroundStyle(.secondary)
                .frame(width: 18)

            VStack(alignment: .leading, spacing: 2) {
                Text(entry.displayTitle)
                    .font(.callout.weight(.medium))
                    .lineLimit(1)
                    .truncationMode(.middle)

                formatBadge(entry.formatSummary)
            }

            Spacer(minLength: 8)

            miniStatePill(entry.state)

            HStack(spacing: 6) {
                if entry.state == .completed {
                    Button("Reveal in Finder") {
                        store.revealInFinder(paths: entry.outputFiles, fallbackDirectory: entry.outputDir)
                    }
                    .controlSize(.small)
                } else {
                    Button("Retry") {
                        store.loadURLFromHistory(entry)
                    }
                    .controlSize(.small)
                }

                Button("Copy URL") {
                    store.copyURL(entry.url)
                }
                .controlSize(.small)

                Button {
                    store.deleteHistoryEntry(entry.id)
                } label: {
                    Image(systemName: "trash")
                }
                .controlSize(.small)
                .help("Remove from history")
                .accessibilityLabel("Remove \(entry.displayTitle) from history")
            }
        }
        .padding(.vertical, 8)
    }

    private func formatBadge(_ text: String) -> some View {
        Text(text)
            .font(.caption2.weight(.medium))
            .foregroundStyle(.secondary)
            .padding(.horizontal, 6)
            .padding(.vertical, 1.5)
            .background(Color.secondary.opacity(0.12), in: RoundedRectangle(cornerRadius: 4, style: .continuous))
    }

    private func miniStatePill(_ state: JobState) -> some View {
        let fg: Color
        let bg: Color
        switch state {
        case .completed:
            fg = colorScheme == .dark
                ? Color(red: 0.290, green: 0.871, blue: 0.502)
                : Color(red: 0.082, green: 0.502, blue: 0.239)
            bg = colorScheme == .dark
                ? Color(red: 0.290, green: 0.871, blue: 0.502).opacity(0.10)
                : Color(red: 0.941, green: 0.992, blue: 0.957)
        case .failed:
            fg = colorScheme == .dark
                ? Color(red: 0.973, green: 0.443, blue: 0.443)
                : Color(red: 0.725, green: 0.110, blue: 0.110)
            bg = colorScheme == .dark
                ? Color(red: 0.973, green: 0.443, blue: 0.443).opacity(0.10)
                : Color(red: 0.996, green: 0.949, blue: 0.949)
        case .preparing, .downloading, .processing:
            fg = .accentColor
            bg = Color.accentColor.opacity(0.14)
        case .queued, .cancelled:
            fg = .secondary
            bg = Color.secondary.opacity(0.12)
        }

        return Text(state.pillLabel)
            .font(.caption2.weight(.semibold))
            .foregroundStyle(fg)
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(bg, in: Capsule())
    }

    private var cardBackground: Color {
        colorScheme == .dark ? Color(nsColor: .controlBackgroundColor) : Color(nsColor: .windowBackgroundColor)
    }
}
