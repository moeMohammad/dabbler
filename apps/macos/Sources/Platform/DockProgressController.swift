import AppKit
import Foundation

/// What the Dock progress bar shows. The bar is about 100 pt wide, so half-percent steps are as fine
/// as it can draw.
enum DockProgressAppearance: Equatable {
    case indeterminate
    case determinate(halfPercentSteps: Int)

    init(percent: Double?) {
        if let percent, percent.isFinite {
            self = .determinate(halfPercentSteps: Int((min(max(percent, 0), 100) * 2).rounded()))
        } else {
            self = .indeterminate
        }
    }
}

@MainActor
final class DockProgressController {
    private var progressIndicator: NSProgressIndicator?
    private var containerView: NSView?
    private var drawnAppearance: DockProgressAppearance?
    private let isRunningUnderTests: Bool

    init(isRunningUnderTests: Bool = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil) {
        self.isRunningUnderTests = isRunningUnderTests
    }

    func update(percent: Double?, isActive: Bool) {
        guard !isRunningUnderTests, let app = NSApp else { return }
        let dockTile = app.dockTile

        guard isActive else {
            reset()
            return
        }

        // Called for every job event. Redrawing the tile means a round trip to the Dock, so skip it
        // when the bar would look the same.
        let appearance = DockProgressAppearance(percent: percent)
        guard appearance != drawnAppearance else { return }
        drawnAppearance = appearance

        let indicator = ensureDockOverlay(on: dockTile)
        switch appearance {
        case let .determinate(halfPercentSteps):
            indicator.isIndeterminate = false
            indicator.minValue = 0
            indicator.maxValue = 100
            indicator.doubleValue = Double(halfPercentSteps) / 2
        case .indeterminate:
            indicator.isIndeterminate = true
            indicator.startAnimation(nil)
        }
        dockTile.display()
    }

    func notifyCompletionBounce() {
        guard !isRunningUnderTests, let app = NSApp else { return }
        if !app.isActive {
            app.requestUserAttention(.informationalRequest)
        }
    }

    func reset() {
        guard !isRunningUnderTests, let app = NSApp else { return }
        if containerView != nil {
            progressIndicator?.stopAnimation(nil)
            app.dockTile.contentView = nil
            app.dockTile.display()
            progressIndicator = nil
            containerView = nil
            drawnAppearance = nil
        }
    }

    private func ensureDockOverlay(on dockTile: NSDockTile) -> NSProgressIndicator {
        if let existing = progressIndicator {
            return existing
        }

        let size = dockTile.size
        let container = NSView(frame: NSRect(origin: .zero, size: size))

        let iconView = NSImageView(frame: NSRect(origin: .zero, size: size))
        iconView.image = NSApp?.applicationIconImage
        iconView.imageScaling = .scaleProportionallyUpOrDown
        container.addSubview(iconView)

        let barHeight: CGFloat = max(12, size.height * 0.11)
        let horizontalPadding: CGFloat = max(8, size.width * 0.08)
        let barFrame = NSRect(
            x: horizontalPadding,
            y: max(6, size.height * 0.08),
            width: size.width - horizontalPadding * 2,
            height: barHeight
        )

        let indicator = NSProgressIndicator(frame: barFrame)
        indicator.style = .bar
        indicator.controlSize = .regular
        indicator.minValue = 0
        indicator.maxValue = 100
        container.addSubview(indicator)

        dockTile.contentView = container
        self.containerView = container
        self.progressIndicator = indicator
        return indicator
    }
}
