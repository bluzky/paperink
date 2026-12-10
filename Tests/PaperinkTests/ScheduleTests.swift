import Foundation
import Testing
@testable import Paperink

@Suite("Schedule")
struct ScheduleTests {
    let rules = [
        ScheduleRule(minuteOfDay: 20 * 60, action: .preset("Evening")),   // unsorted on purpose
        ScheduleRule(minuteOfDay: 8 * 60, action: .preset("Office")),
        ScheduleRule(minuteOfDay: 23 * 60, action: .off),
    ]

    // MARK: activeRule

    @Test(arguments: [
        (8, 0, ScheduleAction.preset("Office"), true),
        (12, 0, .preset("Office"), true),
        (19, 59, .preset("Office"), true),
        (20, 0, .preset("Evening"), true),
        (23, 0, .off, true),
        (0, 30, .off, false),        // before the first rule: last night's rule still applies
        (7, 59, .off, false),
    ])
    func activeRule(hour: Int, minute: Int, expected: ScheduleAction, firedToday: Bool) throws {
        let (rule, day) = try #require(Scheduler.activeRule(in: rules, at: today(hour, minute)))
        #expect(rule.action == expected)
        #expect(Calendar.current.isDateInToday(day) == firedToday)
    }

    @Test func noRulesMeansNothingActive() {
        #expect(Scheduler.activeRule(in: [], at: Date()) == nil)
    }

    @Test func singleRuleIsAlwaysActive() throws {
        let one = [ScheduleRule(minuteOfDay: 600, action: .off)]
        #expect(try #require(Scheduler.activeRule(in: one, at: today(9, 0))).0.action == .off)
        #expect(try #require(Scheduler.activeRule(in: one, at: today(11, 0))).0.action == .off)
    }

    // MARK: tick

    /// A scheduler on throwaway settings with a clock the test controls.
    final class Harness {
        let store = TempDefaults()
        let settings: Settings
        var clock = today(12, 0)
        lazy var scheduler = Scheduler(settings: settings, defaults: store.defaults,
                                       now: { [unowned self] in self.clock }, observe: false)

        init(rules: [ScheduleRule]) {
            settings = store.makeSettings()
            settings.scheduleRules = rules
            settings.scheduleEnabled = true
        }
    }

    @Test func appliesActivePresetAndTurnsFilterOn() {
        let h = Harness(rules: rules)
        h.scheduler.tick()
        #expect(h.settings.enabled)
        #expect(h.settings.currentPreset?.name == "Office")
    }

    @Test func doesNothingWhenDisabled() {
        let h = Harness(rules: rules)
        h.settings.scheduleEnabled = false
        h.scheduler.tick()
        #expect(!h.settings.enabled)
        #expect(h.settings.currentPreset?.name == "Default")
    }

    @Test func manualChangeLastsUntilNextRule() {
        let h = Harness(rules: rules)
        h.scheduler.tick()
        h.settings.apply(preset("Gallery"))          // user picks something else
        h.clock = today(15, 0)
        h.scheduler.tick()
        #expect(h.settings.currentPreset?.name == "Gallery")

        h.clock = today(20, 0)                       // next rule time
        h.scheduler.tick()
        #expect(h.settings.currentPreset?.name == "Evening")
    }

    @Test func offRuleTurnsFilterOff() {
        let h = Harness(rules: rules)
        h.settings.enabled = true
        h.clock = today(23, 30)
        h.scheduler.tick()
        #expect(!h.settings.enabled)
    }

    @Test func missingPresetIsSkipped() {
        let h = Harness(rules: [ScheduleRule(minuteOfDay: 0, action: .preset("Gone"))])
        h.scheduler.tick()
        #expect(!h.settings.enabled)
        #expect(h.settings.currentPreset?.name == "Default")
    }

    @Test func appliesCustomPresets() {
        let h = Harness(rules: [ScheduleRule(minuteOfDay: 0, action: .preset("Mine"))])
        h.settings.addPreset(preset("Evening"), named: "Mine")
        h.settings.apply(preset("Office"))
        h.scheduler.tick()
        #expect(h.settings.currentPreset?.name == "Mine")
    }

    @Test func ruleCodableRoundTrip() throws {
        let data = try JSONEncoder().encode(rules)
        #expect(try JSONDecoder().decode([ScheduleRule].self, from: data) == rules)
    }
}
