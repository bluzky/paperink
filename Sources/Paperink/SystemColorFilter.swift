import Foundation

/// Drives macOS's own Accessibility colour filter (System Settings › Accessibility › Display ›
/// Color Filters) through MediaAccessibility.framework. Grayscale at a partial intensity is a
/// system-wide desaturation done by the display pipeline: no capture, no lag, no permission.
///
/// These MADisplayFilterPref* functions are exported but undocumented, so they are looked up at
/// runtime and the whole feature turns itself off if any of them is missing.
final class SystemColorFilter {
    static let shared = SystemColorFilter()

    private static let colorCategory = 1   // "__Color__" category
    private static let grayscaleType = 1   // MADisplayFilterType for Grayscale

    private typealias GetEnabled = @convention(c) (Int) -> Bool
    private typealias SetEnabled = @convention(c) (Int, Bool) -> Void
    private typealias GetType = @convention(c) (Int) -> Int
    private typealias SetType = @convention(c) (Int, Int) -> Void
    private typealias GetDouble = @convention(c) () -> Double
    private typealias SetDouble = @convention(c) (Double) -> Void

    private let getEnabled: GetEnabled?
    private let setEnabled: SetEnabled?
    private let getType: GetType?
    private let setType: SetType?
    private let getGray: GetDouble?
    private let setGray: SetDouble?

    private struct Saved { let enabled: Bool; let type: Int; let intensity: Double }
    private var saved: Saved?
    private let savedKey = "savedSystemColorFilter"

    var isAvailable: Bool {
        getEnabled != nil && setEnabled != nil && getType != nil && setType != nil && getGray != nil && setGray != nil
    }

    private init() {
        let h = dlopen("/System/Library/Frameworks/MediaAccessibility.framework/MediaAccessibility", RTLD_NOW)
        func sym<T>(_ name: String, _: T.Type) -> T? {
            guard let h, let p = dlsym(h, name) else { return nil }
            return unsafeBitCast(p, to: T.self)
        }
        getEnabled = sym("MADisplayFilterPrefGetCategoryEnabled", GetEnabled.self)
        setEnabled = sym("MADisplayFilterPrefSetCategoryEnabled", SetEnabled.self)
        getType = sym("MADisplayFilterPrefGetType", GetType.self)
        setType = sym("MADisplayFilterPrefSetType", SetType.self)
        getGray = sym("MADisplayFilterPrefGetGrayscaleCorrectionIntensity", GetDouble.self)
        setGray = sym("MADisplayFilterPrefSetGrayscaleCorrectionIntensity", SetDouble.self)

        // If the app quit without restoring (crash, force quit), put the user's settings back now.
        if let d = UserDefaults.standard.dictionary(forKey: savedKey),
           let e = d["enabled"] as? Bool, let t = d["type"] as? Int, let i = d["intensity"] as? Double {
            saved = Saved(enabled: e, type: t, intensity: i)
            restore()
        }
    }

    /// Desaturate the whole screen. `saturation` 1 = normal colour, 0 = full grayscale.
    func apply(saturation: Double) {
        guard isAvailable else { return }
        if saved == nil {
            let s = Saved(enabled: getEnabled!(Self.colorCategory), type: getType!(Self.colorCategory),
                          intensity: getGray!())
            saved = s
            UserDefaults.standard.set(["enabled": s.enabled, "type": s.type, "intensity": s.intensity],
                                      forKey: savedKey)
        }
        let intensity = min(1, max(0, 1 - saturation))
        setType!(Self.colorCategory, Self.grayscaleType)
        setGray!(intensity)
        setEnabled!(Self.colorCategory, intensity > 0.001)
    }

    /// Put back whatever colour filter the user had before.
    func restore() {
        guard isAvailable, let s = saved else { return }
        setGray!(s.intensity)
        setType!(Self.colorCategory, s.type)
        setEnabled!(Self.colorCategory, s.enabled)
        saved = nil
        UserDefaults.standard.removeObject(forKey: savedKey)
    }
}
