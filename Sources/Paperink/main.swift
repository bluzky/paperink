import AppKit
import Combine
import SwiftUI

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private let settings = Settings.shared
    private var manager: FilterManager!
    private var statusItem: NSStatusItem!
    private var settingsWindow: NSWindow?
    private var scheduler: Scheduler!
    private var bag = Set<AnyCancellable>()

    func applicationDidFinishLaunching(_ notification: Notification) {
        _ = SystemColorFilter.shared  // restores the user's colour filter if we crashed last time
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

        HotKeyCenter.shared.onPress = { Settings.shared.enabled.toggle() }
        settings.$hotKey.removeDuplicates()
            .sink { HotKeyCenter.shared.register($0) }
            .store(in: &bag)

        scheduler = Scheduler()
    }

    // Opening the app again (Finder, `open`, Spotlight) shows Settings, since there is no Dock icon.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        openSettings()
        return false
    }

    func applicationWillTerminate(_ notification: Notification) {
        manager.stopAll()
    }

    // Rebuild the menu each time it opens so checkmarks are current.
    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()

        let toggle = NSMenuItem(title: "E-ink filter", action: #selector(toggle), keyEquivalent: "")
        if let (key, mods) = settings.hotKey.menuKeyEquivalent {
            toggle.keyEquivalent = key
            toggle.keyEquivalentModifierMask = mods
        }
        toggle.state = settings.enabled ? .on : .off
        menu.addItem(toggle)
        menu.addItem(.separator())

        menu.addItem(NSMenuItem.sectionHeader(title: "Preset"))
        let current = settings.currentPreset?.name
        for (i, p) in settings.allPresets.enumerated() {
            if i == Preset.builtIn.count { menu.addItem(.separator()) }  // custom presets below
            let item = NSMenuItem(title: p.name, action: #selector(pickPreset(_:)), keyEquivalent: "")
            item.tag = i
            item.state = p.name == current ? .on : .off
            item.toolTip = p.note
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

    @objc private func pickPreset(_ sender: NSMenuItem) {
        let presets = settings.allPresets
        guard presets.indices.contains(sender.tag) else { return }
        settings.apply(presets[sender.tag])
        if !settings.enabled { settings.enabled = true }
    }

    @objc func openSettings() {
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
        // Don't focus a control on open: focusing one scrolls the form away from the top.
        settingsWindow?.makeFirstResponder(nil)
    }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
