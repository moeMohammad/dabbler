import SwiftUI
import XCTest
@testable import Dabbler

final class StudioPaletteContrastTests: XCTestCase {
    func testSmallTextMeetsWCAGAAOnEverySurface() {
        for scheme in [ColorScheme.light, .dark] {
            let palette = StudioPalette(colorScheme: scheme)
            let surfaces = [
                palette.surfacePrimary, palette.surfaceSidebar, palette.surfaceInput,
                palette.surfaceControl, palette.logBg, palette.dangerBg,
            ]
            for (index, surface) in surfaces.enumerated() {
                for (name, text) in [("secondary", palette.textSecondary), ("tertiary", palette.textTertiary), ("danger", palette.danger)] {
                    XCTAssertGreaterThanOrEqual(
                        contrast(text, on: surface, over: palette.surfacePrimary), 4.5,
                        "\(name) text on surface \(index), \(scheme)"
                    )
                }
            }
        }
    }

    private func contrast(_ text: Color, on surface: Color, over base: Color) -> Double {
        let environment = EnvironmentValues()
        let top = surface.resolve(in: environment)
        let bottom = base.resolve(in: environment)
        let alpha = Double(top.opacity)
        func blend(_ a: Float, _ b: Float) -> Double { Double(a) * alpha + Double(b) * (1 - alpha) }

        let foreground = text.resolve(in: environment)
        let first = luminance(Double(foreground.red), Double(foreground.green), Double(foreground.blue))
        let second = luminance(blend(top.red, bottom.red), blend(top.green, bottom.green), blend(top.blue, bottom.blue))
        return (max(first, second) + 0.05) / (min(first, second) + 0.05)
    }

    private func luminance(_ red: Double, _ green: Double, _ blue: Double) -> Double {
        func linear(_ value: Double) -> Double {
            value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }
}
