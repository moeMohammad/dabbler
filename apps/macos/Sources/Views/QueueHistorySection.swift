import DownloaderCore
import SwiftUI

struct QueueHistorySection: View {
    @Bindable var store: DownloaderStore

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        let sessionJobs = store.filteredSessionJobs
        let historyEntries = store.filteredHistoryEntries
        let visibleCount = sessionJobs.count + historyEntries.count

        VStack(alignment: .leading, spacing: 0) {
            sidebarHeader(palette: palette)
                .padding(.horizontal, 20)
                .padding(.top, 18)
                .padding(.bottom, 12)

            filterUnderlineTabs(palette: palette)
                .padding(.horizontal, 20)

            Rectangle()
                .fill(palette.borderHairline)
                .frame(height: 1)

            if visibleCount == 0 {
                emptyState(palette: palette)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollView {
                    rowStack(sessionJobs: sessionJobs, historyEntries: historyEntries, palette: palette)
                        .padding(.vertical, 6)
                }
                .frame(maxHeight: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    // MARK: - Header & Minimal Underline Tabs

    private func sidebarHeader(palette: StudioPalette) -> some View {
        HStack(alignment: .center, spacing: 8) {
            Text("Downloads")
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(palette.textPrimary)

            Spacer(minLength: 8)

            clearControl(palette: palette)
        }
    }

    @ViewBuilder
    private func clearControl(palette: StudioPalette) -> some View {
        let hasDone = store.hasFinishedJobs
        let hasHistory = !store.recentHistoryEntries.isEmpty

        if hasDone && hasHistory {
            Menu("Clear") {
                Button("Clear Done") {
                    store.clearFinishedJobs()
                }
                Button("Clear History", role: .destructive) {
                    store.clearHistory()
                }
            }
            .menuStyle(.borderlessButton)
            .font(.system(size: 12, weight: .regular))
            .foregroundStyle(palette.textSecondary)
            .fixedSize()
            .help("Clear finished downloads or saved history")
            .accessibilityLabel("Clear downloads or history")
        } else if hasDone {
            Button("Clear Done") {
                store.clearFinishedJobs()
            }
            .buttonStyle(QuietTextButtonStyle(palette: palette))
        } else if hasHistory {
            Button("Clear History") {
                store.clearHistory()
            }
            .buttonStyle(QuietTextButtonStyle(palette: palette))
        }
    }

    private func filterUnderlineTabs(palette: StudioPalette) -> some View {
        HStack(spacing: 18) {
            ForEach(QueueFilter.allCases) { filter in
                let isSelected = store.selectedQueueFilter == filter
                let count = store.count(for: filter)

                Button {
                    store.selectedQueueFilter = filter
                } label: {
                    VStack(spacing: 8) {
                        HStack(spacing: 4) {
                            Text(filter.label)
                                .font(.system(size: 12, weight: isSelected ? .semibold : .regular))
                                .foregroundStyle(isSelected ? palette.textPrimary : palette.textSecondary)

                            if count > 0 {
                                Text("\(count)")
                                    .font(.system(size: 11.5, weight: .regular))
                                    .monospacedDigit()
                                    .foregroundStyle(isSelected ? palette.textSecondary : palette.textTertiary)
                            }
                        }

                        Rectangle()
                            .fill(isSelected ? palette.textPrimary : .clear)
                            .frame(height: 2)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Filter \(filter.label), \(count) \(count == 1 ? "item" : "items")")
                .accessibilityAddTraits(isSelected ? [.isSelected] : [])
            }

            Spacer(minLength: 0)
        }
    }

    // MARK: - Airy Hairline-Separated Rows

    private func rowStack(
        sessionJobs: [JobSnapshot],
        historyEntries: [HistoryEntryDto],
        palette: StudioPalette
    ) -> some View {
        LazyVStack(spacing: 0) {
            ForEach(Array(sessionJobs.enumerated()), id: \.element.id) { index, job in
                QuietSessionRow(
                    job: job,
                    palette: palette,
                    reduceMotion: reduceMotion,
                    onSelect: { store.focusSessionJob(job.id) },
                    onCancel: { store.cancelJob(job.id) },
                    onReveal: { store.revealInFinder(paths: job.outputFiles, fallbackDirectory: job.outputDir) },
                    onCopyURL: { store.copyURL(job.url) },
                    retryLabel: store.retryLabel(for: job),
                    onRetry: { store.retryJob(job.id) },
                    onRemove: { store.removeJob(job.id) }
                )

                if index < sessionJobs.count - 1 || !historyEntries.isEmpty {
                    Rectangle()
                        .fill(palette.borderHairline)
                        .frame(height: 1)
                        .padding(.horizontal, 20)
                }
            }

            ForEach(Array(historyEntries.enumerated()), id: \.element.id) { index, entry in
                QuietHistoryRow(
                    entry: entry,
                    palette: palette,
                    onReveal: { store.revealInFinder(paths: entry.outputFiles, fallbackDirectory: entry.outputDir) },
                    onRetry: { store.loadURLFromHistory(entry) },
                    onCopyURL: { store.copyURL(entry.url) },
                    onRemove: { store.deleteHistoryEntry(entry.id) }
                )

                if index < historyEntries.count - 1 {
                    Rectangle()
                        .fill(palette.borderHairline)
                        .frame(height: 1)
                        .padding(.horizontal, 20)
                }
            }
        }
    }

    // MARK: - Quiet Empty State

    private func emptyState(palette: StudioPalette) -> some View {
        let message: String = {
            switch store.selectedQueueFilter {
            case .all:
                return "No downloads yet"
            case .active:
                return "No active downloads"
            case .history:
                return "No history yet"
            }
        }()

        return Text(message)
            .font(.system(size: 12.5))
            .foregroundStyle(palette.textTertiary)
            .padding(.vertical, 40)
            .frame(maxWidth: .infinity, alignment: .center)
    }
}

// MARK: - Row Action Button

private struct RowActionButton: View {
    let symbol: String
    let help: String
    let label: String
    let palette: StudioPalette
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
        }
        .buttonStyle(QuietIconButtonStyle(palette: palette))
        .help(help)
        .accessibilityLabel(label)
    }
}

// MARK: - Session Row

private struct QuietSessionRow: View {
    let job: JobSnapshot
    let palette: StudioPalette
    let reduceMotion: Bool
    let onSelect: () -> Void
    let onCancel: () -> Void
    let onReveal: () -> Void
    let onCopyURL: () -> Void
    let retryLabel: String
    let onRetry: () -> Void
    let onRemove: () -> Void

    @State private var isHovered = false

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            SourceIconView(target: job.target, size: 14.5)
                .foregroundStyle(palette.textSecondary)
                .frame(width: 18)

            VStack(alignment: .leading, spacing: 3) {
                Text(job.displayTitle)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(palette.textPrimary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .help(job.url)

                metadataLine(
                    format: job.formatSummary,
                    statusText: job.rowStatusSummary,
                    state: job.state,
                    palette: palette
                )

                if job.state.isActive {
                    FlatProgressBar(job: job, palette: palette, reduceMotion: reduceMotion, height: 2)
                        .padding(.top, 3)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            HStack(spacing: 2) {
                switch job.state {
                case .queued, .preparing, .downloading, .processing:
                    RowActionButton(symbol: "xmark", help: "Cancel download", label: "Cancel \(job.displayTitle)", palette: palette, action: onCancel)

                case .completed:
                    RowActionButton(symbol: "folder", help: "Reveal in Finder", label: "Reveal \(job.displayTitle) in Finder", palette: palette, action: onReveal)

                case .failed, .cancelled:
                    RowActionButton(symbol: "arrow.clockwise", help: retryLabel, label: "\(retryLabel) for \(job.displayTitle)", palette: palette, action: onRetry)
                }

                if job.state.isTerminal {
                    RowActionButton(symbol: "link", help: "Copy URL", label: "Copy URL for \(job.displayTitle)", palette: palette, action: onCopyURL)
                    RowActionButton(symbol: "trash", help: "Remove from list", label: "Remove \(job.displayTitle)", palette: palette, action: onRemove)
                }
            }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 11)
        .background(isHovered ? palette.surfaceHover : .clear)
        .contentShape(Rectangle())
        .onTapGesture {
            onSelect()
        }
        .onHover { hovering in
            isHovered = hovering
        }
    }
}

// MARK: - History Row

private struct QuietHistoryRow: View {
    let entry: HistoryEntryDto
    let palette: StudioPalette
    let onReveal: () -> Void
    let onRetry: () -> Void
    let onCopyURL: () -> Void
    let onRemove: () -> Void

    @State private var isHovered = false

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            SourceIconView(target: entry.target, size: 14.5)
                .foregroundStyle(palette.textSecondary)
                .frame(width: 18)

            VStack(alignment: .leading, spacing: 3) {
                Text(entry.displayTitle)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(palette.textPrimary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .help(entry.url)

                metadataLine(
                    format: entry.formatSummary,
                    statusText: entry.state.quietStatusLabel,
                    state: entry.state,
                    palette: palette
                )
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            HStack(spacing: 2) {
                if entry.state == .completed {
                    RowActionButton(symbol: "folder", help: "Reveal in Finder", label: "Reveal \(entry.displayTitle) in Finder", palette: palette, action: onReveal)
                } else {
                    RowActionButton(symbol: "arrow.clockwise", help: "Load link to retry", label: "Load \(entry.displayTitle) to retry", palette: palette, action: onRetry)
                }
                RowActionButton(symbol: "link", help: "Copy URL", label: "Copy URL for \(entry.displayTitle)", palette: palette, action: onCopyURL)
                RowActionButton(symbol: "trash", help: "Remove from history", label: "Remove \(entry.displayTitle) from history", palette: palette, action: onRemove)
            }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 11)
        .background(isHovered ? palette.surfaceHover : .clear)
        .onHover { hovering in
            isHovered = hovering
        }
    }
}

// MARK: - Single Quiet Typographic Metadata Line

private func metadataLine(
    format: String,
    statusText: String,
    state: JobState,
    palette: StudioPalette
) -> some View {
    HStack(spacing: 5) {
        Text("\(format) ·")
            .font(.system(size: 12, weight: .regular))
            .monospacedDigit()
            .foregroundStyle(palette.textSecondary)

        if state == .failed {
            Circle()
                .fill(palette.danger)
                .frame(width: 5.5, height: 5.5)
                .accessibilityHidden(true)
        }

        Text(statusText)
            .font(.system(size: 12, weight: state.isActive || state == .failed ? .medium : .regular))
            .monospacedDigit()
            .foregroundStyle(palette.statusTextColor(for: state))
    }
    .lineLimit(1)
}
