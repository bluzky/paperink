// Composes the app icon: Assets/AppIcon.png centred on a warm paper-coloured tile.
// macOS 26+ puts any icon that doesn't fill its rounded square (ours has a transparent page
// curl) on a grey plate, so the icon brings its own opaque background.
//
//     swift scripts/app-icon.swift Assets/AppIcon.png out.png             # macOS: square, the system rounds it
//     swift scripts/app-icon.swift --rounded Assets/AppIcon.png out.png   # Windows: corners cut here

import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

var args = CommandLine.arguments
let rounded = args.contains("--rounded")
args.removeAll { $0 == "--rounded" }
guard args.count == 3,
      let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: args[1]) as CFURL, nil),
      let art = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
    FileHandle.standardError.write("usage: app-icon.swift [--rounded] <AppIcon.png> <out.png>\n".data(using: .utf8)!)
    exit(1)
}

let size = 1024
let artScale = 0.80  // artwork width as a share of the tile, like the margin in Apple's own icons
let srgb = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                    space: srgb, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!

func color(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(colorSpace: srgb, components: [CGFloat(hex >> 16 & 0xFF) / 255, CGFloat(hex >> 8 & 0xFF) / 255,
                                           CGFloat(hex & 0xFF) / 255, alpha])!
}

// Windows doesn't shape icons, so cut the corners like macOS does (radius ≈ 22.5% of the side).
if rounded {
    let r = CGFloat(size) * 0.225
    ctx.addPath(CGPath(roundedRect: CGRect(x: 0, y: 0, width: size, height: size),
                       cornerWidth: r, cornerHeight: r, transform: nil))
    ctx.clip()
}

// Warm paper tile, a touch lighter at the top.
let gradient = CGGradient(colorsSpace: srgb, colors: [color(0xF6F1E8), color(0xE9E0D1)] as CFArray,
                          locations: [0, 1])!
ctx.drawLinearGradient(gradient, start: CGPoint(x: 0, y: CGFloat(size)), end: .zero, options: [])

// Artwork, with a soft shadow so the page lifts off the tile.
let side = CGFloat(size) * artScale
let rect = CGRect(x: (CGFloat(size) - side) / 2, y: (CGFloat(size) - side) / 2 + 6, width: side, height: side)
ctx.setShadow(offset: CGSize(width: 0, height: -10), blur: 28, color: color(0x5A4632, 0.22))
ctx.interpolationQuality = .high
ctx.draw(art, in: rect)

let out = URL(fileURLWithPath: args[2])
guard let image = ctx.makeImage(),
      let dest = CGImageDestinationCreateWithURL(out as CFURL, UTType.png.identifier as CFString, 1, nil) else { exit(1) }
CGImageDestinationAddImage(dest, image, nil)
exit(CGImageDestinationFinalize(dest) ? 0 : 1)
