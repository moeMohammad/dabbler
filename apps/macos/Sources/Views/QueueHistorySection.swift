import DownloaderCore
import SwiftUI

struct QueueHistorySection: View {
    @Bindable var store: DownloaderStore
    var isSidebarMode: Bool = false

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
                    .frame(maxWidth: .infinity, maxHeight: isSidebarMode ? .infinity : nil)
            } else if isSidebarMode {
                ScrollView {
                    rowStack(sessionJobs: sessionJobs, historyEntries: historyEntries, palette: palette)
                        .padding(.vertical, 6)
                }
                .frame(maxHeight: .infinity)
            } else {
                rowStack(sessionJobs: sessionJobs, historyEntries: historyEntries, palette: palette)
                    .padding(.vertical, 6)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: isSidebarMode ? .infinity : nil, alignment: .topLeading)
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

// MARK: - Session Row

private struct QuietSessionRow: View {
    let job: JobSnapshot
    let palette: StudioPalette
    let reduceMotion: Bool
    let onSelect: () -> Void
    let onCancel: () -> Void
    let onReveal: () -> Void
    let onCopyURL: () -> Void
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
                    flatMicroProgressBar
                        .padding(.top, 3)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            HStack(spacing: 2) {
                switch job.state {
                case .queued, .preparing, .downloading, .processing:
                    Button(action: onCancel) {
                        Image(systemName: "xmark")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Cancel download")
                    .accessibilityLabel("Cancel \(job.displayTitle)")

                case .completed:
                    Button(action: onReveal) {
                        Image(systemName: "folder")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Reveal in Finder")
                    .accessibilityLabel("Reveal \(job.displayTitle) in Finder")

                    Button(action: onCopyURL) {
                        Image(systemName: "link")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Copy URL")
                    .accessibilityLabel("Copy URL for \(job.displayTitle)")

                    Button(action: onRemove) {
                        Image(systemName: "trash")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Remove from list")
                    .accessibilityLabel("Remove \(job.displayTitle)")

                case .failed, .cancelled:
                    Button(action: onRetry) {
                        Image(systemName: "arrow.clockwise")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Retry download")
                    .accessibilityLabel("Retry \(job.displayTitle)")

                    Button(action: onCopyURL) {
                        Image(systemName: "link")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Copy URL")
                    .accessibilityLabel("Copy URL for \(job.displayTitle)")

                    Button(action: onRemove) {
                        Image(systemName: "trash")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Remove from list")
                    .accessibilityLabel("Remove \(job.displayTitle)")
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

    private var flatMicroProgressBar: some View {
        let fraction: Double = {
            if job.state == .downloading, let pct = job.percent {
                return min(max(Double(pct) / 100.0, 0.04), 1.0)
            }
            return 0.32
        }()

        return GeometryReader { geo in
            ZStack(alignment: .leading) {
                RoundedRectangle(cornerRadius: 1, style: .continuous)
                    .fill(palette.borderHairline)
                RoundedRectangle(cornerRadius: 1, style: .continuous)
                    .fill(palette.accentPrimary)
                    .frame(width: max(geo.size.width * fraction, 6))
                    .animation(reduceMotion ? nil : .linear(duration: 0.12), value: fraction)
            }
        }
        .frame(height: 2)
        .accessibilityHidden(true)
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
                    Button(action: onReveal) {
                        Image(systemName: "folder")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Reveal in Finder")
                    .accessibilityLabel("Reveal \(entry.displayTitle) in Finder")
                } else {
                    Button(action: onRetry) {
                        Image(systemName: "arrow.clockwise")
                    }
                    .buttonStyle(QuietIconButtonStyle(palette: palette))
                    .help("Load link to retry")
                    .accessibilityLabel("Load \(entry.displayTitle) to retry")
                }

                Button(action: onCopyURL) {
                    Image(systemName: "link")
                }
                .buttonStyle(QuietIconButtonStyle(palette: palette))
                .help("Copy URL")
                .accessibilityLabel("Copy URL for \(entry.displayTitle)")

                Button(action: onRemove) {
                    Image(systemName: "trash")
                }
                .buttonStyle(QuietIconButtonStyle(palette: palette))
                .help("Remove from history")
                .accessibilityLabel("Remove \(entry.displayTitle) from history")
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
