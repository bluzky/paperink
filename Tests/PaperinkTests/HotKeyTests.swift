import AppKit
import Carbon.HIToolbox
import Testing
@testable import Paperink

@Suite("Hot keys")
struct HotKeyTests {
    private func key(_ code: Int, _ chars: String, _ flags: NSEvent.ModifierFlags) -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0,
                         windowNumber: 0, context: nil, characters: chars,
                         charactersIgnoringModifiers: chars, isARepeat: false, keyCode: UInt16(code))!
    }

    @Test func displayUsesAppleModifierOrder() {
        #expect(HotKeyCombo.default.display == "⌃⌥⌘E")
        let all = HotKeyCombo(keyCode: kVK_ANSI_K, modifiers: cmdKey | shiftKey | optionKey | controlKey, keyName: "K")
        #expect(all.display == "⌃⌥⇧⌘K")
        #expect(HotKeyCombo.none.display == "None")
    }

    @Test func menuKeyEquivalent() throws {
        let (key, mods) = try #require(HotKeyCombo.default.menuKeyEquivalent)
        #expect(key == "e")
        #expect(mods == [.control, .option, .command])
        // Named keys can't be shown as a menu key equivalent.
        let space = HotKeyCombo(keyCode: kVK_Space, modifiers: cmdKey, keyName: "Space")
        #expect(space.menuKeyEquivalent == nil)
        #expect(HotKeyCombo.none.menuKeyEquivalent == nil)
    }

    @Test func recordsLetterWithModifiers() throws {
        let combo = try HotKeyCombo.from(key(kVK_ANSI_P, "p", [.command, .shift])).get()
        #expect(combo.keyCode == kVK_ANSI_P)
        #expect(combo.modifiers == cmdKey | shiftKey)
        #expect(combo.display == "⇧⌘P")
    }

    @Test func rejectsPlainKeyAndShiftOnly() {
        #expect(throws: HotKeyCombo.RecordError.needsModifier) { try HotKeyCombo.from(key(kVK_ANSI_A, "a", [])).get() }
        #expect(throws: HotKeyCombo.RecordError.needsModifier) { try HotKeyCombo.from(key(kVK_ANSI_A, "A", [.shift])).get() }
    }

    @Test func functionKeysWorkAlone() throws {
        let combo = try HotKeyCombo.from(key(kVK_F5, "\u{F708}", [.function])).get()
        #expect(combo.display == "F5")
    }

    @Test func namedKeys() throws {
        #expect(try HotKeyCombo.from(key(kVK_Space, " ", [.option])).get().display == "⌥Space")
        #expect(try HotKeyCombo.from(key(kVK_LeftArrow, "\u{F702}", [.control])).get().display == "⌃←")
    }

    @Test func codableRoundTrip() throws {
        let data = try JSONEncoder().encode(HotKeyCombo.default)
        #expect(try JSONDecoder().decode(HotKeyCombo.self, from: data) == .default)
    }
}
