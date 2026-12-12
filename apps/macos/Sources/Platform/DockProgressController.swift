import AppKit
import Foundation

@MainActor
final class DockProgressController {
    private var progressIndicator: NSProgressIndicator?
    private var containerView: NSView?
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

        let indicator = ensureDockOverlay(on: dockTile)
        if let percent {
            indicator.isIndeterminate = false
            indicator.minValue = 0
            indicator.maxValue = 100
            indicator.doubleValue = min(max(percent, 0), 100)
        } else {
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
