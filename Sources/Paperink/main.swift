import AppKit
import Carbon.HIToolbox
import Combine
import SwiftUI

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private let settings = Settings.shared
    private var manager: FilterManager!
    private var statusItem: NSStatusItem!
    private var settingsWindow: NSWindow?
    private var hotKey: EventHotKeyRef?
    private var bag = Set<AnyCancellable>()

    func applicationDidFinishLaunching(_ notification: Notification) {
        manager = FilterManager()

        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        let menu = NSMenu()
        menu.delegate = self
        statusItem.menu = menu
        settings.$enabled.receive(on: DispatchQueue.main)
            .sink { [weak self] on in
                self?.statusItem.button?.image = NSImage(
                    systemSymbolName: on ? "book.pages.fill" : "book.pages",
                    accessibilityDescription: "Paperink")
            }
            .store(in: &bag)

        registerHotKey()
    }

    func applicationWillTerminate(_ notification: Notification) {
        manager.stopAll()
    }

    // Rebuild the menu each time it opens so checkmarks are current.
    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()

        let toggle = NSMenuItem(title: "E-ink filter", action: #selector(toggle), keyEquivalent: "e")
        toggle.keyEquivalentModifierMask = [.control, .option, .command]
        toggle.state = settings.enabled ? .on : .off
        menu.addItem(toggle)
        menu.addItem(.separator())

        menu.addItem(NSMenuItem.sectionHeader(title: "Mode"))
        for mode in FilterMode.allCases {
            let item = NSMenuItem(title: mode.title, action: #selector(pickMode(_:)), keyEquivalent: "")
            item.representedObject = mode.rawValue
            item.state = settings.mode == mode ? .on : .off
            menu.addItem(item)
        }
        menu.addItem(.separator())

        menu.addItem(NSMenuItem.sectionHeader(title: "Preset"))
        for (i, p) in Preset.all.enumerated() {
            let item = NSMenuItem(title: p.name, action: #selector(pickPreset(_:)), keyEquivalent: "")
            item.tag = i
            menu.addItem(item)
        }
        menu.addItem(.separator())

        menu.addItem(NSMenuItem(title: "Settings…", action: #selector(openSettings), keyEquivalent: ","))
        menu.addItem(NSMenuItem(title: "Quit Paperink", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
        for item in menu.items where item.action != #selector(NSApplication.terminate(_:)) {
            item.target = self
        }
    }

    @objc func toggle() { settings.enabled.toggle() }

    @objc private func pickMode(_ sender: NSMenuItem) {
        if let raw = sender.representedObject as? String, let m = FilterMode(rawValue: raw) {
            settings.mode = m
        }
    }

    @objc private func pickPreset(_ sender: NSMenuItem) {
        settings.apply(Preset.all[sender.tag])
        if !settings.enabled { settings.enabled = true }
    }

    @objc private func openSettings() {
        if settingsWindow == nil {
            let w = NSWindow(contentViewController: NSHostingController(rootView: SettingsView()))
            w.title = "Paperink"
            w.styleMask = [.titled, .closable]
            w.isReleasedWhenClosed = false
            w.center()
            settingsWindow = w
        }
        NSApp.activate(ignoringOtherApps: true)
        settingsWindow?.makeKeyAndOrderFront(nil)
    }

    // ⌃⌥⌘E toggles the filter from anywhere (Carbon hot keys need no Accessibility permission).
    private func registerHotKey() {
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in
            DispatchQueue.main.async { Settings.shared.enabled.toggle() }
            return noErr
        }, 1, &spec, nil, nil)
        let id = EventHotKeyID(signature: OSType(0x5049_4E4B), id: 1)  // 'PINK'
        RegisterEventHotKey(UInt32(kVK_ANSI_E), UInt32(cmdKey | optionKey | controlKey),
                            id, GetApplicationEventTarget(), 0, &hotKey)
    }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
