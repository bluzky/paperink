import AppKit
import Combine

struct Preset: Codable, Equatable {
    var name: String
    var saturation: Double
    var blackLevel: Double
    var paperR: Double
    var paperG: Double
    var paperB: Double
    var grain: Double
    var grainDensity: Double

    /// One-line description, shown as a tooltip. Built-in presets only.
    var note: String? = nil

    private static func hex(_ v: UInt32) -> (Double, Double, Double) {
        (Double(v >> 16 & 0xFF) / 255, Double(v >> 8 & 0xFF) / 255, Double(v & 0xFF) / 255)
    }

    private static func make(_ name: String, sat: Double, black: Double, paper: UInt32,
                             grain: Double, density: Double, _ note: String) -> Preset {
        let (r, g, b) = hex(paper)
        return Preset(name: name, saturation: sat, blackLevel: black, paperR: r, paperG: g, paperB: b,
                      grain: grain, grainDensity: density, note: note)
    }

    /// Ordered from closest-to-normal to most paper-like.
    static let builtIn: [Preset] = [
        make("Default", sat: 0.41, black: 0.04, paper: 0xF5F1E7, grain: 0.03, density: 1.2,
             "Balanced everyday look: muted colour, soft off-white, faint grain."),
        make("Office", sat: 0.60, black: 0.02, paper: 0xF7F6F3, grain: 0.02, density: 1.5,
             "Lightest touch for work and code: near-white paper, deep blacks, colour still clear."),
        make("Color e-ink", sat: 0.38, black: 0.10, paper: 0xECE8DF, grain: 0.05, density: 1.45,
             "Typical colour e-reader: muted colour, light grey paper, soft blacks."),
        make("Gallery", sat: 0.55, black: 0.08, paper: 0xEEEBE3, grain: 0.04, density: 1.2,
             "Colour e-paper with fuller colour (ACeP / Gallery 3): cool paper, moderate contrast."),
        make("Mono e-ink", sat: 0.00, black: 0.08, paper: 0xF0EEE8, grain: 0.04, density: 1.45,
             "Black and white e-reader (Carta): no colour, neutral paper."),
        make("Evening", sat: 0.35, black: 0.05, paper: 0xF2E0BE, grain: 0.03, density: 1.2,
             "Warm cream paper for night reading, less blue light."),
    ]

    /// True when every value matches (within slider rounding), ignoring the name.
    func sameValues(as o: Preset) -> Bool {
        let a = [saturation, blackLevel, paperR, paperG, paperB, grain, grainDensity]
        let b = [o.saturation, o.blackLevel, o.paperR, o.paperG, o.paperB, o.grain, o.grainDensity]
        return zip(a, b).allSatisfy { abs($0 - $1) < 0.003 }
    }
}

/// Paper colour swatches, from cool white to warm cream (sRGB hex).
let paperSwatches: [UInt32] = [0xFBFBFB, 0xF7F6F3, 0xF5F1E7, 0xF0ECE4, 0xEFE6D4, 0xF0E0C0, 0xE8E4DA]

/// User settings, persisted in UserDefaults.
final class Settings: ObservableObject {
    static let shared = Settings()
    private let d: UserDefaults

    @Published var enabled: Bool { didSet { d.set(enabled, forKey: "enabled") } }
    @Published var saturation: Double { didSet { d.set(saturation, forKey: "saturation") } }
    @Published var blackLevel: Double { didSet { d.set(blackLevel, forKey: "blackLevel") } }
    @Published var paperR: Double { didSet { d.set(paperR, forKey: "paperR") } }
    @Published var paperG: Double { didSet { d.set(paperG, forKey: "paperG") } }
    @Published var paperB: Double { didSet { d.set(paperB, forKey: "paperB") } }
    @Published var grain: Double { didSet { d.set(grain, forKey: "grain") } }
    @Published var grainDensity: Double { didSet { d.set(grainDensity, forKey: "grainDensity") } }
    /// The preset last applied, so the UI can say "Modified from X" after the user moves a slider.
    @Published private(set) var basePresetName: String? { didSet { d.set(basePresetName, forKey: "basePreset") } }
    @Published private(set) var customPresets: [Preset] {
        didSet { d.set(try? JSONEncoder().encode(customPresets), forKey: "customPresets") }
    }

    /// Global shortcut that toggles the filter. `keyCode` < 0 means no shortcut.
    @Published var hotKey: HotKeyCombo {
        didSet { d.set(try? JSONEncoder().encode(hotKey), forKey: "hotKey") }
    }
    @Published var scheduleEnabled: Bool { didSet { d.set(scheduleEnabled, forKey: "scheduleEnabled") } }
    @Published var scheduleRules: [ScheduleRule] {
        didSet { d.set(try? JSONEncoder().encode(scheduleRules), forKey: "scheduleRules") }
    }

    /// `defaults` is injectable so tests can use a throwaway store.
    init(defaults: UserDefaults = .standard) {
        d = defaults
        let p = Preset.builtIn[0]
        d.register(defaults: [
            "enabled": false,
            "saturation": p.saturation, "blackLevel": p.blackLevel,
            "paperR": p.paperR, "paperG": p.paperG, "paperB": p.paperB,
            "grain": p.grain, "grainDensity": p.grainDensity,
        ])
        enabled = d.bool(forKey: "enabled")
        saturation = d.double(forKey: "saturation")
        blackLevel = d.double(forKey: "blackLevel")
        paperR = d.double(forKey: "paperR")
        paperG = d.double(forKey: "paperG")
        paperB = d.double(forKey: "paperB")
        grain = d.double(forKey: "grain")
        grainDensity = d.double(forKey: "grainDensity")
        customPresets = d.data(forKey: "customPresets")
            .flatMap { try? JSONDecoder().decode([Preset].self, from: $0) } ?? []
        basePresetName = d.string(forKey: "basePreset")
        hotKey = d.data(forKey: "hotKey")
            .flatMap { try? JSONDecoder().decode(HotKeyCombo.self, from: $0) } ?? .default
        scheduleEnabled = d.bool(forKey: "scheduleEnabled")
        scheduleRules = d.data(forKey: "scheduleRules")
            .flatMap { try? JSONDecoder().decode([ScheduleRule].self, from: $0) } ?? ScheduleRule.examples
    }

    var allPresets: [Preset] { Preset.builtIn + customPresets }

    /// The current values as a preset with the given name.
    func snapshot(named name: String) -> Preset {
        Preset(name: name, saturation: saturation, blackLevel: blackLevel,
               paperR: paperR, paperG: paperG, paperB: paperB, grain: grain, grainDensity: grainDensity)
    }

    /// The preset whose values match the current settings, if any (custom ones win).
    var currentPreset: Preset? {
        let now = snapshot(named: "")
        return customPresets.first { $0.sameValues(as: now) } ?? Preset.builtIn.first { $0.sameValues(as: now) }
    }

    func isCustom(_ name: String) -> Bool { customPresets.contains { $0.name == name } }
    func isBuiltIn(_ name: String) -> Bool { Preset.builtIn.contains { $0.name == name } }

    var basePreset: Preset? { allPresets.first { $0.name == basePresetName } }

    /// Why `raw` can't be used as a custom preset name, or nil if it can.
    /// `renaming` is the preset being renamed, which may keep its own name.
    func nameProblem(_ raw: String, renaming old: String? = nil) -> String? {
        let name = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if name.isEmpty { return "Enter a name." }
        if isBuiltIn(name) { return "“\(name)” is a built-in preset." }
        if name != old, isCustom(name) { return "You already have a preset called “\(name)”." }
        return nil
    }

    /// Adds a custom preset with `values` under `name`, and makes it the active preset.
    func addPreset(_ values: Preset, named raw: String) {
        let name = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard nameProblem(name) == nil else { return }
        var p = values
        p.name = name
        p.note = nil
        customPresets.append(p)
        apply(p)
    }

    func renamePreset(_ old: String, to raw: String) {
        let name = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard nameProblem(name, renaming: old) == nil,
              let i = customPresets.firstIndex(where: { $0.name == old }) else { return }
        customPresets[i].name = name
        if basePresetName == old { basePresetName = name }
        for j in scheduleRules.indices where scheduleRules[j].action == .preset(old) {
            scheduleRules[j].action = .preset(name)
        }
    }

    /// Overwrites a custom preset with the current values.
    func updatePreset(_ name: String) {
        guard let i = customPresets.firstIndex(where: { $0.name == name }) else { return }
        customPresets[i] = snapshot(named: name)
        basePresetName = name
    }

    func deleteCustomPreset(named name: String) {
        customPresets.removeAll { $0.name == name }
        if basePresetName == name { basePresetName = nil }
    }

    func apply(_ p: Preset) {
        basePresetName = p.name
        saturation = p.saturation
        blackLevel = p.blackLevel
        paperR = p.paperR; paperG = p.paperG; paperB = p.paperB
        grain = p.grain
        grainDensity = p.grainDensity
    }

    func setPaper(hex: UInt32) {
        paperR = Double((hex >> 16) & 0xFF) / 255
        paperG = Double((hex >> 8) & 0xFF) / 255
        paperB = Double(hex & 0xFF) / 255
    }

    func isPaper(hex: UInt32) -> Bool {
        let h = UInt32((paperR * 255).rounded()) << 16 | UInt32((paperG * 255).rounded()) << 8 | UInt32((paperB * 255).rounded())
        return h == hex
    }

    var paperColor: NSColor {
        NSColor(srgbRed: paperR, green: paperG, blue: paperB, alpha: 1)
    }
}
