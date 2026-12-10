import Foundation
import Testing
@testable import Paperink

@Suite("Presets")
struct PresetTests {
    @Test func builtInNamesAreUnique() {
        let names = Preset.builtIn.map(\.name)
        #expect(Set(names).count == names.count)
    }

    @Test func builtInOrder() {
        #expect(Preset.builtIn.map(\.name) == ["Default", "Office", "Color e-ink", "Gallery", "Mono e-ink", "Evening"])
    }

    @Test func builtInValuesAreInRange() {
        for p in Preset.builtIn {
            #expect((0...1).contains(p.saturation), "\(p.name) saturation")
            #expect((0...0.3).contains(p.blackLevel), "\(p.name) black level")
            #expect([p.paperR, p.paperG, p.paperB].allSatisfy { (0...1).contains($0) }, "\(p.name) paper")
            #expect((0...0.25).contains(p.grain), "\(p.name) grain")
            #expect((0.5...2).contains(p.grainDensity), "\(p.name) density")
            #expect(p.note?.isEmpty == false, "\(p.name) note")
        }
    }

    @Test func defaultPresetValues() {
        let p = preset("Default")
        #expect(p.saturation == 0.41)
        #expect(p.blackLevel == 0.04)
        #expect(p.grain == 0.03)
        #expect(p.grainDensity == 1.2)
    }

    @Test func eInkPresetsUseDensity145() {
        #expect(preset("Color e-ink").grainDensity == 1.45)
        #expect(preset("Mono e-ink").grainDensity == 1.45)
    }

    @Test func sameValuesIgnoresNameAndSmallRounding() {
        var a = preset("Office")
        a.name = "Other"
        a.saturation += 0.002
        #expect(a.sameValues(as: preset("Office")))
    }

    @Test func sameValuesDetectsRealChanges() {
        var a = preset("Office")
        a.grain += 0.01
        #expect(!a.sameValues(as: preset("Office")))
    }

    @Test func copyingDropsNote() {
        let copy = Preset(copying: preset("Evening"), name: "Mine")
        #expect(copy.name == "Mine")
        #expect(copy.note == nil)
        #expect(copy.sameValues(as: preset("Evening")))
    }

    @Test func codableRoundTripWithoutNote() throws {
        // Custom presets saved before `note` existed must still decode.
        let json = #"{"name":"Old","saturation":0.5,"blackLevel":0.1,"paperR":1,"paperG":1,"paperB":1,"grain":0.02,"grainDensity":1}"#
        let p = try JSONDecoder().decode(Preset.self, from: Data(json.utf8))
        #expect(p.name == "Old")
        #expect(p.note == nil)
        let again = try JSONDecoder().decode(Preset.self, from: JSONEncoder().encode(p))
        #expect(again == p)
    }
}
