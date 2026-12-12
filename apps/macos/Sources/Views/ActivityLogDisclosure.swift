import SwiftUI

struct ActivityLogDisclosure: View {
    @Bindable var store: DownloaderStore
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            DisclosureGroup(isExpanded: $store.isActivityLogExpanded) {
                logSurface
                    .padding(.top, 10)
            } label: {
                HStack {
                    Text("Activity Log")
                        .font(.headline)

                    Spacer()

                    if store.isActivityLogExpanded {
                        Button("Copy Log") {
                            store.copyActivityLog()
                        }
                        .controlSize(.small)
                        .disabled(store.activityLogs.isEmpty)
                    }

                    Text(store.isActivityLogExpanded ? "Hide output" : "Show output")
                        .font(.caption)
                        .foregroundStyle(.secondary)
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

    private var logSurface: some View {
        let lines = store.activityLogs
        return ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    if lines.isEmpty {
                        Text("No output yet.")
                            .font(.system(size: 11.5, design: .monospaced))
                            .foregroundStyle(logTextColor.opacity(0.6))
                    } else {
                        ForEach(Array(lines.enumerated()), id: \.offset) { idx, line in
                            Text(line)
                                .font(.system(size: 11.5, design: .monospaced))
                                .foregroundStyle(logTextColor)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .textSelection(.enabled)
                                .id(idx)
                        }
                    }
                }
                .padding(12)
            }
            .frame(minHeight: 120, maxHeight: 280)
            .background(logBackground, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            .onChange(of: lines.count) { _, newCount in
                guard newCount > 0 else { return }
                if reduceMotion {
                    proxy.scrollTo(newCount - 1, anchor: .bottom)
                } else {
                    withAnimation(.easeOut(duration: 0.15)) {
                        proxy.scrollTo(newCount - 1, anchor: .bottom)
                    }
                }
            }
        }
    }

    private var logBackground: Color {
        colorScheme == .dark
            ? Color(red: 0.027, green: 0.027, blue: 0.039) // #07070A
            : Color(red: 0.059, green: 0.059, blue: 0.071) // #0F0F12
    }

    private var logTextColor: Color {
        colorScheme == .dark
            ? Color(red: 0.831, green: 0.831, blue: 0.847) // #D4D4D8
            : Color(red: 0.894, green: 0.894, blue: 0.906) // #E4E4E7
    }

    private var cardBackground: Color {
        colorScheme == .dark ? Color(nsColor: .controlBackgroundColor) : Color(nsColor: .windowBackgroundColor)
    }
}
