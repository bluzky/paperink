import AppKit

/// Paper white and black level through the display's gamma tables (CGSetDisplayTransferByFormula).
/// Each channel is remapped on its own: input 0 -> black level, input 1 -> paper colour.
/// Zero lag, no permission, and unlike an alpha overlay it changes whites without lifting blacks.
/// macOS restores the normal tables when the process exits, even after a crash.
enum PaperGamma {
    static func apply(paper: (Double, Double, Double), blackLevel: Double) {
        let top = max(paper.0, paper.1, paper.2, 0.001)
        // Give black a hint of the paper's tint so it reads as ink on that paper, not neutral grey.
        let lo = (blackLevel * paper.0 / top, blackLevel * paper.1 / top, blackLevel * paper.2 / top)
        for id in displays() {
            CGSetDisplayTransferByFormula(id,
                CGGammaValue(lo.0), CGGammaValue(max(paper.0, lo.0)), 1,
                CGGammaValue(lo.1), CGGammaValue(max(paper.1, lo.1)), 1,
                CGGammaValue(lo.2), CGGammaValue(max(paper.2, lo.2)), 1)
        }
    }

    static func restore() {
        CGDisplayRestoreColorSyncSettings()
    }

    private static func displays() -> [CGDirectDisplayID] {
        var count: UInt32 = 0
        CGGetOnlineDisplayList(0, nil, &count)
        var ids = [CGDirectDisplayID](repeating: 0, count: Int(count))
        CGGetOnlineDisplayList(count, &ids, &count)
        return Array(ids.prefix(Int(count)))
    }
}
