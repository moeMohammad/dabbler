import DownloaderCore
import SwiftUI

/// Minimal flat WCAG AA Light & Dark tokens for the Dabbler Quiet Workbench (`docs/specs/UI_UX_SPEC.md` §4).
/// Zero gradients, zero glows, zero per-source window washes.
struct StudioPalette: Sendable {
    let colorScheme: ColorScheme
    let isHighContrast: Bool

    init(colorScheme: ColorScheme, contrast: ColorSchemeContrast = .standard) {
        self.colorScheme = colorScheme
        self.isHighContrast = contrast == .increased
    }

    var isDark: Bool { colorScheme == .dark }

    // MARK: - Flat Neutral Surfaces

    var surfacePrimary: Color {
        isDark
            ? Color(red: 0.078, green: 0.082, blue: 0.094) // #141518
            : Color(red: 1.000, green: 1.000, blue: 1.000) // #FFFFFF
    }

    var surfaceSidebar: Color {
        isDark
            ? Color(red: 0.063, green: 0.067, blue: 0.078) // #101114
            : Color(red: 0.965, green: 0.969, blue: 0.976) // #F6F7F9
    }

    var surfaceInput: Color {
        isDark
            ? Color(red: 0.102, green: 0.106, blue: 0.122) // #1A1B1F
            : Color(red: 1.000, green: 1.000, blue: 1.000) // #FFFFFF
    }

    var surfaceControl: Color {
        isDark
            ? Color(red: 0.110, green: 0.114, blue: 0.133) // #1C1D22
            : Color(red: 0.945, green: 0.949, blue: 0.961) // #F1F2F5
    }

    var surfaceControlActive: Color {
        isDark
            ? Color(red: 0.153, green: 0.161, blue: 0.188) // #272930
            : Color(red: 1.000, green: 1.000, blue: 1.000) // #FFFFFF
    }

    var surfaceHover: Color {
        isDark
            ? Color.white.opacity(0.05)
            : Color.black.opacity(0.04)
    }

    // MARK: - Hairlines & Control Borders

    var borderHairline: Color {
        if isHighContrast {
            return isDark ? Color.white.opacity(0.26) : Color.black.opacity(0.24)
        }
        return isDark ? Color.white.opacity(0.08) : Color.black.opacity(0.08)
    }

    var borderControl: Color {
        if isHighContrast {
            return isDark ? Color.white.opacity(0.42) : Color.black.opacity(0.38)
        }
        return isDark ? Color.white.opacity(0.13) : Color.black.opacity(0.14)
    }

    // MARK: - Text

    var textPrimary: Color {
        isDark
            ? Color(red: 0.953, green: 0.957, blue: 0.965) // #F3F4F6
            : Color(red: 0.067, green: 0.071, blue: 0.078) // #111214
    }

    var textSecondary: Color {
        if isHighContrast {
            return isDark
                ? Color(red: 0.820, green: 0.835, blue: 0.859)
                : Color(red: 0.220, green: 0.243, blue: 0.286)
        }
        return isDark
            ? Color(red: 0.612, green: 0.639, blue: 0.686) // #9CA3AF
            : Color(red: 0.357, green: 0.380, blue: 0.431) // #5B616E
    }

    var textTertiary: Color {
        if isHighContrast {
            return textSecondary
        }
        return isDark
            ? Color(red: 0.522, green: 0.549, blue: 0.600) // #858C99
            : Color(red: 0.400, green: 0.424, blue: 0.478) // #666C7A
    }

    // MARK: - Matte Primary CTA & Single Calm Accent

    var ctaBg: Color {
        isDark
            ? Color(red: 0.957, green: 0.957, blue: 0.961) // #F4F4F5
            : Color(red: 0.094, green: 0.094, blue: 0.106) // #18181B
    }

    var ctaHover: Color {
        isDark
            ? Color(red: 1.000, green: 1.000, blue: 1.000) // #FFFFFF
            : Color(red: 0.153, green: 0.153, blue: 0.165) // #27272A
    }

    var ctaFg: Color {
        isDark
            ? Color(red: 0.067, green: 0.071, blue: 0.078) // #111214
            : Color(red: 1.000, green: 1.000, blue: 1.000) // #FFFFFF
    }

    var accentPrimary: Color {
        isDark
            ? Color(red: 0.376, green: 0.647, blue: 0.980) // #60A5FA
            : Color(red: 0.145, green: 0.388, blue: 0.922) // #2563EB
    }

    // MARK: - Semantic States

    var success: Color {
        isDark
            ? Color(red: 0.290, green: 0.871, blue: 0.502) // #4ADE80
            : Color(red: 0.082, green: 0.502, blue: 0.239) // #15803D
    }

    var warning: Color {
        isDark
            ? Color(red: 0.984, green: 0.749, blue: 0.141) // #FBBF24
            : Color(red: 0.706, green: 0.325, blue: 0.035) // #B45309
    }

    var danger: Color {
        isDark
            ? Color(red: 0.973, green: 0.443, blue: 0.443) // #F87171
            : Color(red: 0.725, green: 0.110, blue: 0.110) // #B91C1C
    }

    var dangerBg: Color {
        isDark
            ? Color(red: 0.973, green: 0.443, blue: 0.443).opacity(0.10)
            : Color(red: 0.996, green: 0.949, blue: 0.949) // #FEF2F2
    }

    // MARK: - Activity Log Surface

    var logBg: Color {
        isDark
            ? Color(red: 0.055, green: 0.059, blue: 0.071) // #0E0F12
            : Color(red: 0.965, green: 0.969, blue: 0.976) // #F6F7F9
    }

    var logText: Color {
        isDark
            ? Color(red: 0.831, green: 0.831, blue: 0.847) // #D4D4D8
            : Color(red: 0.153, green: 0.153, blue: 0.165) // #27272A
    }

    func logLineColor(for kind: TerminalLineKind) -> Color {
        switch kind {
        case .error:
            return danger
        case .warning:
            return warning
        case .plain:
            return logText
        }
    }

    func statusTextColor(for state: JobState) -> Color {
        switch state {
        case .preparing, .downloading, .processing:
            return accentPrimary
        case .completed:
            return success
        case .failed:
            return danger
        case .queued, .cancelled:
            return textSecondary
        }
    }
}

// MARK: - Minimal Quiet Button Styles

struct QuietPrimaryButtonStyle: ButtonStyle {
    let palette: StudioPalette
    let reduceMotion: Bool
    /// `true` renders a 26pt-tall variant for inline banners; the default is the 38pt hero CTA.
    var isCompact: Bool = false
    @State private var isHovered = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: isCompact ? 12.5 : 13.5, weight: .semibold))
            .foregroundStyle(palette.ctaFg)
            .padding(.horizontal, isCompact ? 12 : 18)
            .frame(height: isCompact ? 26 : 38)
            .background(
                RoundedRectangle(cornerRadius: 9, style: .continuous)
                    .fill(configuration.isPressed ? palette.ctaHover : (isHovered ? palette.ctaHover : palette.ctaBg))
            )
            .opacity(configuration.isPressed ? 0.92 : 1.0)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.14), value: isHovered)
            .onHover { hovering in
                isHovered = hovering
            }
    }
}

struct QuietTextButtonStyle: ButtonStyle {
    let palette: StudioPalette
    var tint: Color?
    @State private var isHovered = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 12.5, weight: .medium))
            .foregroundStyle(tint ?? (isHovered ? palette.textPrimary : palette.textSecondary))
            .padding(.horizontal, 6)
            .padding(.vertical, 4)
            .background(
                RoundedRectangle(cornerRadius: 6, style: .continuous)
                    .fill(isHovered ? palette.surfaceHover : .clear)
            )
            .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            .opacity(configuration.isPressed ? 0.78 : 1.0)
            .onHover { hovering in
                isHovered = hovering
            }
    }
}

struct QuietIconButtonStyle: ButtonStyle {
    let palette: StudioPalette
    var size: CGFloat = 26
    @State private var isHovered = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 12.5, weight: .regular))
            .foregroundStyle(isHovered ? palette.textPrimary : palette.textTertiary)
            .frame(width: size, height: size)
            .background(
                RoundedRectangle(cornerRadius: 6, style: .continuous)
                    .fill(configuration.isPressed ? palette.borderHairline : (isHovered ? palette.surfaceHover : .clear))
            )
            .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            .onHover { hovering in
                isHovered = hovering
            }
    }
}

// MARK: - Shared Segmented Track & Error Banner

@MainActor
func flatSegmentedTrack<T: Hashable>(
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

@MainActor
func errorBanner(_ message: String, symbol: String = "exclamationmark.circle", palette: StudioPalette) -> some View {
    HStack(spacing: 8) {
        Image(systemName: symbol)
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

// MARK: - Minimal Monochrome Source Vector Glyphs

/// Crisp custom monochrome vector glyphs for YouTube (rounded-rect play) and Instagram
/// (rounded-square camera outline + centered circular lens + top-right flash dot).
struct SourceIconView: View {
    let target: DownloadTarget
    var size: CGFloat = 14

    var body: some View {
        Group {
            switch target {
            case .youTube:
                youTubeGlyph
            case .instagram:
                instagramGlyph
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    private var strokeWidth: CGFloat {
        max(1.25, size * 0.10)
    }

    private var youTubeGlyph: some View {
        let rectWidth = size - strokeWidth
        let rectHeight = size * 0.74
        let cornerRadius = size * 0.22

        return ZStack {
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .strokeBorder(style: StrokeStyle(lineWidth: strokeWidth, lineCap: .round, lineJoin: .round))
                .frame(width: rectWidth, height: rectHeight)

            PlayTriangleShape()
                .fill()
                .frame(width: size * 0.27, height: size * 0.29)
                .offset(x: size * 0.03)
        }
    }

    private var instagramGlyph: some View {
        let boxSize = size - strokeWidth * 0.6
        let cornerRadius = boxSize * 0.28
        let lensSize = boxSize * 0.43
        let dotSize = max(1.4, boxSize * 0.125)

        return ZStack {
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .strokeBorder(style: StrokeStyle(lineWidth: strokeWidth, lineCap: .round, lineJoin: .round))
                .frame(width: boxSize, height: boxSize)

            Circle()
                .strokeBorder(lineWidth: strokeWidth)
                .frame(width: lensSize, height: lensSize)

            Circle()
                .fill()
                .frame(width: dotSize, height: dotSize)
                .offset(x: boxSize * 0.255, y: -boxSize * 0.255)
        }
    }
}

private struct PlayTriangleShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.minX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.closeSubpath()
        return path
    }
}
