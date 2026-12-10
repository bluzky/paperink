import AppKit
import Carbon.HIToolbox

/// A global shortcut: a virtual key code plus Carbon modifier flags.
struct HotKeyCombo: Codable, Equatable {
    var keyCode: Int        // kVK_* code; -1 = no shortcut
    var modifiers: Int      // Carbon cmdKey | optionKey | controlKey | shiftKey
    var keyName: String     // what the key shows, e.g. "E", "Space", "F5"

    static let `default` = HotKeyCombo(keyCode: kVK_ANSI_E, modifiers: cmdKey | optionKey | controlKey, keyName: "E")
    static let none = HotKeyCombo(keyCode: -1, modifiers: 0, keyName: "")

    var isSet: Bool { keyCode >= 0 }

    /// "⌃⌥⌘E", in Apple's modifier order.
    var display: String {
        guard isSet else { return "None" }
        var s = ""
        if modifiers & controlKey != 0 { s += "⌃" }
        if modifiers & optionKey != 0 { s += "⌥" }
        if modifiers & shiftKey != 0 { s += "⇧" }
        if modifiers & cmdKey != 0 { s += "⌘" }
        return s + keyName
    }

    /// For the menu item, which can only show a single character key.
    var menuKeyEquivalent: (String, NSEvent.ModifierFlags)? {
        guard isSet, keyName.count == 1 else { return nil }
        var f: NSEvent.ModifierFlags = []
        if modifiers & controlKey != 0 { f.insert(.control) }
        if modifiers & optionKey != 0 { f.insert(.option) }
        if modifiers & shiftKey != 0 { f.insert(.shift) }
        if modifiers & cmdKey != 0 { f.insert(.command) }
        return (keyName.lowercased(), f)
    }

    private static let functionKeys: [Int: String] = [
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4", kVK_F5: "F5", kVK_F6: "F6",
        kVK_F7: "F7", kVK_F8: "F8", kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12",
        kVK_F13: "F13", kVK_F14: "F14", kVK_F15: "F15", kVK_F16: "F16", kVK_F17: "F17",
        kVK_F18: "F18", kVK_F19: "F19", kVK_F20: "F20",
    ]
    private static let namedKeys: [Int: String] = [
        kVK_Space: "Space", kVK_Return: "↩", kVK_Tab: "⇥", kVK_LeftArrow: "←", kVK_RightArrow: "→",
        kVK_UpArrow: "↑", kVK_DownArrow: "↓", kVK_Home: "↖", kVK_End: "↘", kVK_PageUp: "⇞",
        kVK_PageDown: "⇟", kVK_ForwardDelete: "⌦",
    ]

    /// Builds a combo from a key press, or explains why it can't be used.
    static func from(_ event: NSEvent) -> Result<HotKeyCombo, RecordError> {
        let code = Int(event.keyCode)
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        var mods = 0
        if flags.contains(.command) { mods |= cmdKey }
        if flags.contains(.option) { mods |= optionKey }
        if flags.contains(.control) { mods |= controlKey }
        if flags.contains(.shift) { mods |= shiftKey }

        let isFunctionKey = functionKeys[code] != nil
        // Without ⌘, ⌥ or ⌃ the shortcut would steal ordinary typing (F-keys are the exception).
        guard isFunctionKey || mods & (cmdKey | optionKey | controlKey) != 0 else {
            return .failure(.needsModifier)
        }
        let name = functionKeys[code] ?? namedKeys[code]
            ?? event.charactersIgnoringModifiers?.uppercased().trimmingCharacters(in: .whitespacesAndNewlines)
        guard let name, !name.isEmpty else { return .failure(.unsupportedKey) }
        return .success(HotKeyCombo(keyCode: code, modifiers: mods, keyName: name))
    }

    enum RecordError: Error {
        case needsModifier, unsupportedKey
        var message: String {
            switch self {
            case .needsModifier: return "Include ⌘, ⌥ or ⌃ (F-keys work alone)."
            case .unsupportedKey: return "That key can't be used."
            }
        }
    }
}

/// Registers one system-wide hot key with Carbon (needs no Accessibility permission).
final class HotKeyCenter: ObservableObject {
    static let shared = HotKeyCenter()
    var onPress: () -> Void = {}
    /// True when the last registration failed because another app already uses the shortcut.
    @Published private(set) var conflict = false
    private var current: HotKeyCombo = .none

    private var ref: EventHotKeyRef?
    private var handlerInstalled = false

    /// Registers `combo`, replacing the previous shortcut. Returns false if another app owns it.
    @discardableResult
    func register(_ combo: HotKeyCombo) -> Bool {
        installHandler()
        unregister()
        current = combo
        guard combo.isSet else { conflict = false; return true }
        let id = EventHotKeyID(signature: OSType(0x5049_4E4B), id: 1)  // 'PINK'
        let status = RegisterEventHotKey(UInt32(combo.keyCode), UInt32(combo.modifiers), id,
                                         GetApplicationEventTarget(), 0, &ref)
        conflict = status != noErr
        return !conflict
    }

    /// Whether `combo` can be registered (it is tried and then the current shortcut restored).
    func isAvailable(_ combo: HotKeyCombo) -> Bool {
        guard combo.isSet, combo != current else { return true }
        let saved = current
        let ok = register(combo)
        register(saved)
        return ok
    }

    /// Stop listening while the user records a new shortcut, so pressing the old one doesn't fire.
    func pause() { unregister() }
    func resume() { register(current) }

    func unregister() {
        if let ref { UnregisterEventHotKey(ref) }
        ref = nil
    }

    private func installHandler() {
        guard !handlerInstalled else { return }
        handlerInstalled = true
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in
            DispatchQueue.main.async { HotKeyCenter.shared.onPress() }
            return noErr
        }, 1, &spec, nil, nil)
    }
}
