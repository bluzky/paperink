import Foundation
@testable import Paperink

/// A throwaway UserDefaults store, so tests never touch the real app settings.
final class TempDefaults {
    let name = "paperink.tests.\(UUID().uuidString)"
    let defaults: UserDefaults

    init() { defaults = UserDefaults(suiteName: name)! }
    deinit { defaults.removePersistentDomain(forName: name) }

    func makeSettings() -> Settings { Settings(defaults: defaults) }
}

/// A fixed time today, in the current calendar.
func today(_ hour: Int, _ minute: Int) -> Date {
    Calendar.current.date(bySettingHour: hour, minute: minute, second: 0, of: Date())!
}

func preset(_ name: String) -> Preset {
    Preset.builtIn.first { $0.name == name }!
}
