import SwiftUI

struct ActivityLogDisclosure: View {
    @Bindable var store: DownloaderStore

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let palette = StudioPalette(colorScheme: colorScheme, contrast: contrast)
        let lines = store.activityLogs

        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Button {
                    store.toggleActivityLog()
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: store.isActivityLogExpanded ? "chevron.down" : "chevron.right")
                            .font(.system(size: 10, weight: .medium))
                            .foregroundStyle(palette.textTertiary)
                            .frame(width: 10)

                        Text("Activity Log")
                            .font(.system(size: 12.5, weight: .medium))
                            .foregroundStyle(palette.textSecondary)

                        if !lines.isEmpty {
                            Text("(\(lines.count))")
                                .font(.system(size: 12, weight: .regular))
                                .monospacedDigit()
                                .foregroundStyle(palette.textTertiary)
                        }

                        Spacer(minLength: 4)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("Toggle Activity Log (⇧⌘L)")
                .accessibilityLabel(store.isActivityLogExpanded ? "Hide Activity Log" : "Show Activity Log")
                .accessibilityValue("\(lines.count) \(lines.count == 1 ? "line" : "lines")")

                Button("Copy") {
                    store.copyActivityLog()
                }
                .buttonStyle(QuietTextButtonStyle(palette: palette))
                .disabled(lines.isEmpty)
                .opacity(lines.isEmpty ? 0.4 : 1.0)
                .help("Copy activity log")
                .accessibilityLabel("Copy activity log")
            }
            .frame(height: 36)

            if store.isActivityLogExpanded {
                logPane(lines: lines, palette: palette)
                    .padding(.bottom, 14)
                    .transition(.opacity)
            }
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.isActivityLogExpanded)
    }

    private func logPane(lines: [String], palette: StudioPalette) -> some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 3) {
                    if lines.isEmpty {
                        Text("No output yet.")
                            .font(.system(size: 11.5, design: .monospaced))
                            .foregroundStyle(palette.textTertiary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    } else {
                        ForEach(Array(lines.enumerated()), id: \.offset) { idx, line in
                            let kind = TerminalLineKind.classify(line)
                            Text(line)
                                .font(.system(size: 11.5, design: .monospaced))
                                .foregroundStyle(palette.logLineColor(for: kind))
                                .lineSpacing(2)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .textSelection(.enabled)
                                .id(idx)
                        }
                    }
                }
                .padding(12)
            }
            .frame(minHeight: 130, maxHeight: 220)
            .background(palette.logBg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .strokeBorder(palette.borderHairline, lineWidth: 1)
            )
            .onAppear {
                proxy.scrollTo(lines.count - 1, anchor: .bottom)
            }
            // The lines themselves, because the count stops changing once the log is full.
            .onChange(of: lines) { _, newLines in
                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.14)) {
                    proxy.scrollTo(newLines.count - 1, anchor: .bottom)
                }
            }
        }
    }
}
