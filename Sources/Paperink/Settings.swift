import AppKit
import Combine

enum FilterMode: String, CaseIterable, Identifiable {
    case full   // ScreenCaptureKit + Metal shader (needs Screen Recording)
    case lite   // static paper tint + grain overlay (no permission)

    var id: String { rawValue }
    var title: String {
        switch self {
        case .full: return "Full (shader)"
        case .lite: return "Lite (overlay only)"
        }
    }
}

struct Preset {
    let name: String
    let saturation: Double
    let blackLevel: Double
    let paper: (Double, Double, Double)
    let contrastCurve: Double
    let levels: Double
    let dither: Double
    let grain: Double
    let coarseColor: Bool

    static let all: [Preset] = [
        Preset(name: "Kaleido 3", saturation: 0.40, blackLevel: 0.12,
               paper: (0.910, 0.894, 0.855), contrastCurve: 0.35, levels: 16,
               dither: 1.0, grain: 0.06, coarseColor: true),
        Preset(name: "Gallery 3", saturation: 0.60, blackLevel: 0.08,
               paper: (0.930, 0.918, 0.885), contrastCurve: 0.25, levels: 32,
               dither: 0.8, grain: 0.04, coarseColor: false),
        Preset(name: "Soft paper", saturation: 0.70, blackLevel: 0.06,
               paper: (0.960, 0.945, 0.910), contrastCurve: 0.10, levels: 64,
               dither: 0.5, grain: 0.03, coarseColor: false),
    ]
}

/// User settings, persisted in UserDefaults.
final class Settings: ObservableObject {
    static let shared = Settings()
    private let d = UserDefaults.standard

    @Published var enabled: Bool { didSet { d.set(enabled, forKey: "enabled") } }
    @Published var mode: FilterMode { didSet { d.set(mode.rawValue, forKey: "mode") } }
    @Published var saturation: Double { didSet { d.set(saturation, forKey: "saturation") } }
    @Published var blackLevel: Double { didSet { d.set(blackLevel, forKey: "blackLevel") } }
    @Published var paperR: Double { didSet { d.set(paperR, forKey: "paperR") } }
    @Published var paperG: Double { didSet { d.set(paperG, forKey: "paperG") } }
    @Published var paperB: Double { didSet { d.set(paperB, forKey: "paperB") } }
    @Published var contrastCurve: Double { didSet { d.set(contrastCurve, forKey: "contrastCurve") } }
    @Published var levels: Double { didSet { d.set(levels, forKey: "levels") } }
    @Published var dither: Double { didSet { d.set(dither, forKey: "dither") } }
    @Published var grain: Double { didSet { d.set(grain, forKey: "grain") } }
    @Published var coarseColor: Bool { didSet { d.set(coarseColor, forKey: "coarseColor") } }

    private init() {
        let p = Preset.all[0]
        d.register(defaults: [
            "enabled": false, "mode": FilterMode.full.rawValue,
            "saturation": p.saturation, "blackLevel": p.blackLevel,
            "paperR": p.paper.0, "paperG": p.paper.1, "paperB": p.paper.2,
            "contrastCurve": p.contrastCurve, "levels": p.levels,
            "dither": p.dither, "grain": p.grain, "coarseColor": p.coarseColor,
        ])
        enabled = d.bool(forKey: "enabled")
        mode = FilterMode(rawValue: d.string(forKey: "mode") ?? "") ?? .full
        saturation = d.double(forKey: "saturation")
        blackLevel = d.double(forKey: "blackLevel")
        paperR = d.double(forKey: "paperR")
        paperG = d.double(forKey: "paperG")
        paperB = d.double(forKey: "paperB")
        contrastCurve = d.double(forKey: "contrastCurve")
        levels = d.double(forKey: "levels")
        dither = d.double(forKey: "dither")
        grain = d.double(forKey: "grain")
        coarseColor = d.bool(forKey: "coarseColor")
    }

    func apply(_ p: Preset) {
        saturation = p.saturation
        blackLevel = p.blackLevel
        (paperR, paperG, paperB) = p.paper
        contrastCurve = p.contrastCurve
        levels = p.levels
        dither = p.dither
        grain = p.grain
        coarseColor = p.coarseColor
    }

    /// Uniforms for the shader. Layout must match `Params` in Shader.swift.
    var shaderParams: ShaderParams {
        ShaderParams(
            paper: SIMD4(Float(paperR), Float(paperG), Float(paperB), 1),
            a: SIMD4(Float(saturation), Float(blackLevel), Float(contrastCurve), Float(levels)),
            b: SIMD4(Float(dither), Float(grain), coarseColor ? 1 : 0, 0)
        )
    }

    var paperColor: NSColor {
        NSColor(srgbRed: paperR, green: paperG, blue: paperB, alpha: 1)
    }
}

struct ShaderParams {
    var paper: SIMD4<Float>
    var a: SIMD4<Float>
    var b: SIMD4<Float>
}
