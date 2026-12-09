import AppKit
import CoreMedia
import CoreVideo
import Metal
import QuartzCore
import ScreenCaptureKit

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

protocol ScreenFilter: AnyObject {
    func update(_ settings: Settings)
    func stop()
}

extension NSScreen {
    var displayID: CGDirectDisplayID {
        (deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value ?? 0
    }
}

// MARK: - Shared Metal state

final class Renderer {
    static let shared = Renderer()
    let device: MTLDevice
    let queue: MTLCommandQueue
    let pipeline: MTLRenderPipelineState

    private init() {
        device = MTLCreateSystemDefaultDevice()!
        queue = device.makeCommandQueue()!
        let lib = try! device.makeLibrary(source: einkShaderSource, options: nil)
        let desc = MTLRenderPipelineDescriptor()
        desc.vertexFunction = lib.makeFunction(name: "eink_vertex")
        desc.fragmentFunction = lib.makeFunction(name: "eink_fragment")
        desc.colorAttachments[0].pixelFormat = .bgra8Unorm
        pipeline = try! device.makeRenderPipelineState(descriptor: desc)
    }
}

// MARK: - Full mode: ScreenCaptureKit -> Metal shader -> overlay

final class FullScreenFilter: NSObject, ScreenFilter, SCStreamOutput, SCStreamDelegate {
    private let window: OverlayWindow
    private let metalLayer = CAMetalLayer()
    private let renderQueue = DispatchQueue(label: "paperink.render", qos: .userInteractive)
    private var stream: SCStream?
    private var textureCache: CVMetalTextureCache?
    private let screen: NSScreen
    private let onFailure: (Error) -> Void

    // Touched only on renderQueue.
    private var params: ShaderParams
    private var lastBuffer: CVPixelBuffer?

    init(screen: NSScreen, settings: Settings, onFailure: @escaping (Error) -> Void) {
        self.screen = screen
        self.onFailure = onFailure
        self.params = settings.shaderParams
        window = OverlayWindow(screen: screen)
        super.init()

        let r = Renderer.shared
        CVMetalTextureCacheCreate(nil, nil, r.device, nil, &textureCache)

        metalLayer.device = r.device
        metalLayer.pixelFormat = .bgra8Unorm
        metalLayer.framebufferOnly = true
        metalLayer.isOpaque = false   // transparent until the first frame arrives
        metalLayer.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        metalLayer.contentsScale = screen.backingScaleFactor
        metalLayer.maximumDrawableCount = 3
        metalLayer.presentsWithTransaction = false
        let view = NSView(frame: NSRect(origin: .zero, size: screen.frame.size))
        view.wantsLayer = true
        view.layer = metalLayer
        window.contentView = view
        window.orderFrontRegardless()

        Task { await start() }
    }

    private func start() async {
        do {
            let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
            guard let display = content.displays.first(where: { $0.displayID == screen.displayID }) else {
                throw NSError(domain: "Paperink", code: 1, userInfo: [NSLocalizedDescriptionKey: "Display not found"])
            }
            // Exclude every overlay window of ours so the stream never captures its own output.
            let myPID = ProcessInfo.processInfo.processIdentifier
            let ownOverlays = content.windows.filter {
                $0.owningApplication?.processID == myPID && $0.windowLayer >= Int(CGWindowLevelForKey(.screenSaverWindow))
            }
            let filter = SCContentFilter(display: display, excludingWindows: ownOverlays)

            let scale = screen.backingScaleFactor
            let config = SCStreamConfiguration()
            config.width = Int(CGFloat(display.width) * scale)
            config.height = Int(CGFloat(display.height) * scale)
            config.pixelFormat = kCVPixelFormatType_32BGRA
            config.colorSpaceName = CGColorSpace.sRGB
            config.showsCursor = false
            config.queueDepth = 4
            let fps = max(screen.maximumFramesPerSecond, 60)
            config.minimumFrameInterval = CMTime(value: 1, timescale: CMTimeScale(fps))

            await MainActor.run {
                metalLayer.drawableSize = CGSize(width: config.width, height: config.height)
            }

            let s = SCStream(filter: filter, configuration: config, delegate: self)
            try s.addStreamOutput(self, type: .screen, sampleHandlerQueue: renderQueue)
            try await s.startCapture()
            stream = s
        } catch {
            await MainActor.run { onFailure(error) }
        }
    }

    func update(_ settings: Settings) {
        let p = settings.shaderParams
        renderQueue.async { [weak self] in
            guard let self else { return }
            self.params = p
            if let buf = self.lastBuffer { self.render(buf) }  // redraw even if the screen is idle
        }
    }

    func stop() {
        let s = stream
        stream = nil
        Task { try? await s?.stopCapture() }
        window.orderOut(nil)
        window.close()
    }

    // MARK: SCStreamOutput

    func stream(_ stream: SCStream, didOutputSampleBuffer sb: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let attachments = CMSampleBufferGetSampleAttachmentsArray(sb, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let raw = attachments.first?[.status] as? Int,
              SCFrameStatus(rawValue: raw) == .complete,
              let pb = CMSampleBufferGetImageBuffer(sb) else { return }
        lastBuffer = pb
        render(pb)
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        DispatchQueue.main.async { self.onFailure(error) }
    }

    // MARK: Rendering (renderQueue)

    private func render(_ pb: CVPixelBuffer) {
        guard let cache = textureCache else { return }
        let w = CVPixelBufferGetWidth(pb), h = CVPixelBufferGetHeight(pb)
        var cvTex: CVMetalTexture?
        CVMetalTextureCacheCreateTextureFromImage(nil, cache, pb, nil, .bgra8Unorm, w, h, 0, &cvTex)
        guard let cvTex, let tex = CVMetalTextureGetTexture(cvTex),
              let drawable = metalLayer.nextDrawable() else { return }

        let r = Renderer.shared
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = drawable.texture
        pass.colorAttachments[0].loadAction = .dontCare
        pass.colorAttachments[0].storeAction = .store

        guard let cb = r.queue.makeCommandBuffer(),
              let enc = cb.makeRenderCommandEncoder(descriptor: pass) else { return }
        var p = params
        enc.setRenderPipelineState(r.pipeline)
        enc.setFragmentTexture(tex, index: 0)
        enc.setFragmentBytes(&p, length: MemoryLayout<ShaderParams>.stride, index: 0)
        enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        enc.endEncoding()
        cb.addCompletedHandler { _ in _ = cvTex }  // keep the IOSurface texture alive until the GPU is done
        cb.present(drawable)
        cb.commit()
        if !metalLayer.isOpaque { DispatchQueue.main.async { self.metalLayer.isOpaque = true } }
    }
}

// MARK: - Lite mode: paper tint + static grain, no capture

final class LiteScreenFilter: ScreenFilter {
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
        view.tint = settings.paperColor
        // Alpha-blending the paper colour lifts black to roughly `blackLevel` and warms whites.
        view.tintAlpha = min(0.4, settings.blackLevel * 1.3 + (1 - settings.saturation) * 0.08)
        view.grain = settings.grain
        view.needsDisplay = true
    }

    func stop() {
        window.orderOut(nil)
        window.close()
    }
}

final class GrainView: NSView {
    var tint: NSColor = .white
    var tintAlpha: Double = 0.1
    var grain: Double = 0.05

    private static let grainPattern: NSColor = {
        let size = 256
        var bytes = [UInt8](repeating: 0, count: size * size * 4)
        var seed: UInt64 = 0x9E3779B97F4A7C15
        for i in 0..<(size * size) {
            seed = seed &* 6364136223846793005 &+ 1442695040888963407
            let n = UInt8((seed >> 56) & 0xFF)
            bytes[i * 4 + 3] = n   // black, alpha = noise (premultiplied: rgb stays 0)
        }
        let ctx = CGContext(data: &bytes, width: size, height: size, bitsPerComponent: 8,
                            bytesPerRow: size * 4, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let img = NSImage(cgImage: ctx.makeImage()!, size: NSSize(width: size / 2, height: size / 2))
        return NSColor(patternImage: img)
    }()

    override func draw(_ dirtyRect: NSRect) {
        NSColor.clear.setFill()
        dirtyRect.fill()
        tint.withAlphaComponent(tintAlpha).setFill()
        dirtyRect.fill(using: .sourceOver)
        NSGraphicsContext.current?.saveGraphicsState()
        NSGraphicsContext.current?.cgContext.setAlpha(min(1, grain * 3))
        Self.grainPattern.setFill()
        dirtyRect.fill(using: .sourceOver)
        NSGraphicsContext.current?.restoreGraphicsState()
    }
}
