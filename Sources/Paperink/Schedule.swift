import AppKit
import Combine

enum ScheduleAction: Codable, Hashable {
    case preset(String)
    case off
}

/// "Every day at hh:mm, do this."
struct ScheduleRule: Codable, Identifiable, Equatable {
    var id = UUID()
    var minuteOfDay: Int          // 0..<1440
    var action: ScheduleAction

    static let examples: [ScheduleRule] = [
        ScheduleRule(minuteOfDay: 8 * 60, action: .preset("Office")),
        ScheduleRule(minuteOfDay: 20 * 60, action: .preset("Evening")),
    ]
}

/// Applies the schedule. Each rule fires once per day at its time; on launch, wake, or when the
/// rules change, it catches up to the rule that should currently be in effect. A manual change
/// after that is left alone until the next rule's time.
final class Scheduler {
    private let settings: Settings
    private let defaults: UserDefaults
    private let now: () -> Date
    private var timer: Timer?
    private var bag = Set<AnyCancellable>()
    private let lastKey = "scheduleLastApplied"

    /// `observe: false` skips the timer and notifications, so tests drive `tick()` themselves.
    init(settings: Settings = .shared, defaults: UserDefaults = .standard,
         now: @escaping () -> Date = Date.init, observe: Bool = true) {
        self.settings = settings
        self.defaults = defaults
        self.now = now
        guard observe else { return }

        Publishers.CombineLatest(settings.$scheduleEnabled, settings.$scheduleRules)
            .debounce(for: .milliseconds(300), scheduler: DispatchQueue.main)
            .sink { [weak self] _ in self?.tick() }
            .store(in: &bag)

        NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.didWakeNotification)
            .sink { [weak self] _ in self?.tick() }
            .store(in: &bag)

        let t = Timer(timeInterval: 15, repeats: true) { [weak self] _ in self?.tick() }
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    /// The rule in effect at `now` and the date it last fired.
    static func activeRule(in rules: [ScheduleRule], at now: Date = Date()) -> (ScheduleRule, Date)? {
        guard !rules.isEmpty else { return nil }
        let cal = Calendar.current
        let minute = cal.component(.hour, from: now) * 60 + cal.component(.minute, from: now)
        let sorted = rules.sorted { $0.minuteOfDay < $1.minuteOfDay }
        let today = cal.startOfDay(for: now)
        if let r = sorted.last(where: { $0.minuteOfDay <= minute }) {
            return (r, today)
        }
        // Before today's first rule: yesterday's last rule is still in effect.
        return (sorted.last!, cal.date(byAdding: .day, value: -1, to: today)!)
    }

    func tick() {
        guard settings.scheduleEnabled,
              let (rule, day) = Self.activeRule(in: settings.scheduleRules, at: now()) else { return }
        let key = "\(rule.id.uuidString)@\(Int(day.timeIntervalSince1970))"
        guard defaults.string(forKey: lastKey) != key else { return }
        defaults.set(key, forKey: lastKey)

        switch rule.action {
        case .off:
            settings.enabled = false
        case .preset(let name):
            guard let p = settings.allPresets.first(where: { $0.name == name }) else { return }
            settings.apply(p)
            settings.enabled = true
        }
    }
}
