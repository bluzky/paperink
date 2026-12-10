import Foundation
import Testing
@testable import Paperink

@Suite("Settings")
struct SettingsTests {
    let store = TempDefaults()

    // MARK: Defaults and persistence

    @Test func freshSettingsUseDefaultPreset() {
        let s = store.makeSettings()
        #expect(!s.enabled)
        #expect(s.currentPreset?.name == "Default")
        #expect(s.hotKey == .default)
        #expect(!s.scheduleEnabled)
        #expect(s.scheduleRules.map(\.action) == [.preset("Office"), .preset("Evening")])
    }

    @Test func valuesPersistAcrossInstances() {
        let s = store.makeSettings()
        s.apply(preset("Evening"))
        s.enabled = true
        s.addPreset(s.snapshot(named: ""), named: "Mine")
        s.hotKey = HotKeyCombo(keyCode: 3, modifiers: 256, keyName: "F")
        s.scheduleEnabled = true
        s.scheduleRules = [ScheduleRule(minuteOfDay: 90, action: .off)]

        let t = store.makeSettings()
        #expect(t.enabled)
        #expect(t.currentPreset?.name == "Mine")   // custom presets win over equal built-ins
        #expect(t.basePresetName == "Mine")
        #expect(t.customPresets.map(\.name) == ["Mine"])
        #expect(t.hotKey == s.hotKey)
        #expect(t.scheduleEnabled)
        #expect(t.scheduleRules == s.scheduleRules)
    }

    // MARK: Applying and matching

    @Test func applySetsValuesAndBase() {
        let s = store.makeSettings()
        s.apply(preset("Mono e-ink"))
        #expect(s.saturation == 0)
        #expect(s.basePresetName == "Mono e-ink")
        #expect(s.currentPreset?.name == "Mono e-ink")
    }

    @Test func changingASliderClearsCurrentButKeepsBase() {
        let s = store.makeSettings()
        s.apply(preset("Office"))
        s.grain = 0.2
        #expect(s.currentPreset == nil)
        #expect(s.basePreset?.name == "Office")
    }

    @Test func paperHexRoundTrip() {
        let s = store.makeSettings()
        s.setPaper(hex: 0xF5F1E7)
        #expect(s.isPaper(hex: 0xF5F1E7))
        #expect(!s.isPaper(hex: 0xF5F1E8))
    }

    // MARK: Names

    @Test func nameProblems() {
        let s = store.makeSettings()
        s.addPreset(s.snapshot(named: ""), named: "Mine")
        #expect(s.nameProblem("") == "Enter a name.")
        #expect(s.nameProblem("   ") == "Enter a name.")
        #expect(s.nameProblem("Office") == "“Office” is a built-in preset.")
        #expect(s.nameProblem("Mine") == "You already have a preset called “Mine”.")
        #expect(s.nameProblem("Mine", renaming: "Mine") == nil)
        #expect(s.nameProblem("Fresh") == nil)
    }

    // MARK: Custom preset lifecycle

    @Test func addTrimsNameDropsNoteAndApplies() {
        let s = store.makeSettings()
        s.addPreset(preset("Evening"), named: "  Night  ")
        #expect(s.customPresets.map(\.name) == ["Night"])
        #expect(s.customPresets[0].note == nil)
        #expect(s.currentPreset?.name == "Night")
        #expect(s.basePresetName == "Night")
    }

    @Test func addRejectsInvalidNames() {
        let s = store.makeSettings()
        s.addPreset(preset("Evening"), named: "Office")
        s.addPreset(preset("Evening"), named: "")
        #expect(s.customPresets.isEmpty)
    }

    @Test func renameUpdatesBaseAndSchedule() {
        let s = store.makeSettings()
        s.addPreset(preset("Evening"), named: "Night")
        s.scheduleRules = [ScheduleRule(minuteOfDay: 1200, action: .preset("Night"))]
        s.renamePreset("Night", to: "Late")
        #expect(s.customPresets.map(\.name) == ["Late"])
        #expect(s.basePresetName == "Late")
        #expect(s.scheduleRules[0].action == .preset("Late"))
    }

    @Test func renameRefusesTakenName() {
        let s = store.makeSettings()
        s.addPreset(preset("Evening"), named: "A")
        s.addPreset(preset("Office"), named: "B")
        s.renamePreset("A", to: "B")
        #expect(s.customPresets.map(\.name) == ["A", "B"])
    }

    @Test func updateSavesCurrentValues() {
        let s = store.makeSettings()
        s.addPreset(preset("Evening"), named: "Night")
        s.grain = 0.1
        #expect(s.currentPreset == nil)
        s.updatePreset("Night")
        #expect(s.customPresets[0].grain == 0.1)
        #expect(s.currentPreset?.name == "Night")
    }

    @Test func deleteClearsBase() {
        let s = store.makeSettings()
        s.addPreset(preset("Evening"), named: "Night")
        s.deleteCustomPreset(named: "Night")
        #expect(s.customPresets.isEmpty)
        #expect(s.basePresetName == nil)
        #expect(s.allPresets.count == Preset.builtIn.count)
    }
}
