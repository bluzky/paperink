import AppKit

/// Borderless, click-through window covering one screen, above the menu bar.
final class OverlayWindow: NSWindow {
    init(screen: NSScreen) {
        super.init(contentRect: screen.frame, styleMask: .borderless, backing: .buffered, defer: false)
        setFrame(screen.frame, display: false)
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        ignoresMouseEvents = true
        level = .screenSaver
        collectionBehavior = [.canJoinAllSpaces, .stationary, .fullScreenAuxiliary, .ignoresCycle]
        sharingType = .none
        isReleasedWhenClosed = false
        animationBehavior = .none
    }
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

// MARK: - Static paper grain on one screen

final class PaperOverlay {
    private let window: OverlayWindow
    private let view: GrainView

    init(screen: NSScreen, settings: Settings) {
        window = OverlayWindow(screen: screen)
        view = GrainView(frame: NSRect(origin: .zero, size: screen.frame.size))
        window.contentView = view
        update(settings)
        window.orderFrontRegardless()
    }

    func update(_ settings: Settings) {
        // Paper colour and black level are done by PaperGamma; this layer only adds grain.
        view.grain = settings.grain
        view.density = settings.grainDensity
        view.needsDisplay = true
    }

    func stop() {
        window.orderOut(nil)
        window.close()
    }
}

final class GrainView: NSView {
    var grain: Double = 0.05

    var density: Double = 1.0 {
        didSet { if density != oldValue { pattern = Self.makePattern(density: density) } }
    }
    private lazy var pattern = Self.makePattern(density: density)

    /// One 256×256 tile of random noise, rendered as black with alpha = noise.
    private static let noiseImage: CGImage = {
        let size = 256
        var bytes = [UInt8](repeating: 0, count: size * size * 4)
        var seed: UInt64 = 0x9E3779B97F4A7C15
        for i in 0..<(size * size) {
            seed = seed &* 6364136223846793005 &+ 1442695040888963407
            bytes[i * 4 + 3] = UInt8((seed >> 56) & 0xFF)   // premultiplied: rgb stays 0
        }
        let ctx = CGContext(data: &bytes, width: size, height: size, bitsPerComponent: 8,
                            bytesPerRow: size * 4, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        return ctx.makeImage()!
    }()

    /// Density 1.0 = one grain per point; higher packs grains tighter (2.0 = one per Retina pixel).
    private static func makePattern(density: Double) -> NSColor {
        let pts = 256 / max(0.25, density)
        return NSColor(patternImage: NSImage(cgImage: noiseImage, size: NSSize(width: pts, height: pts)))
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.clear.setFill()
        dirtyRect.fill()
        NSGraphicsContext.current?.saveGraphicsState()
        NSGraphicsContext.current?.cgContext.setAlpha(min(1, grain * 3))
        pattern.setFill()
        dirtyRect.fill(using: .sourceOver)
        NSGraphicsContext.current?.restoreGraphicsState()
    }
}
