import AppKit
import Combine

/// Owns one ScreenFilter per NSScreen and rebuilds them when settings or screens change.
final class FilterManager {
    private let settings = Settings.shared
    private var filters: [ScreenFilter] = []
    private var bag = Set<AnyCancellable>()
    private var failureCount = 0

    init() {
        Publishers.CombineLatest(settings.$enabled, settings.$mode)
            .removeDuplicates { $0 == $1 }
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.rebuild() }
            .store(in: &bag)

        settings.objectWillChange
            .debounce(for: .milliseconds(16), scheduler: DispatchQueue.main)
            .sink { [weak self] in
                guard let self else { return }
                self.filters.forEach { $0.update(self.settings) }
            }
            .store(in: &bag)

        let nc = NotificationCenter.default
        nc.publisher(for: NSApplication.didChangeScreenParametersNotification)
            .merge(with: NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.didWakeNotification))
            .debounce(for: .milliseconds(500), scheduler: DispatchQueue.main)
            .sink { [weak self] _ in self?.rebuild() }
            .store(in: &bag)
    }

    func rebuild() {
        filters.forEach { $0.stop() }
        filters.removeAll()
        guard settings.enabled else { return }

        switch settings.mode {
        case .lite:
            filters = NSScreen.screens.map { LiteScreenFilter(screen: $0, settings: settings) }
        case .full:
            guard CGPreflightScreenCaptureAccess() else {
                settings.enabled = false
                requestPermission()
                return
            }
            filters = NSScreen.screens.map { screen in
                FullScreenFilter(screen: screen, settings: settings) { [weak self] error in
                    self?.handleFailure(error)
                }
            }
        }
    }

    func stopAll() {
        filters.forEach { $0.stop() }
        filters.removeAll()
    }

    private func handleFailure(_ error: Error) {
        NSLog("Paperink: capture failed: \(error)")
        failureCount += 1
        guard settings.enabled, settings.mode == .full else { return }
        if failureCount <= 3 {
            // Streams often stop on sleep/display changes; try again shortly.
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.rebuild() }
        } else {
            failureCount = 0
            settings.enabled = false
            let alert = NSAlert()
            alert.messageText = "Full mode stopped"
            alert.informativeText = "Screen capture failed: \(error.localizedDescription)\n\nYou can use Lite mode, which needs no capture."
            NSApp.activate(ignoringOtherApps: true)
            alert.runModal()
        }
    }

    private func requestPermission() {
        CGRequestScreenCaptureAccess()
        let alert = NSAlert()
        alert.messageText = "Screen Recording permission needed"
        alert.informativeText = """
        Full mode reads the screen, runs the e-ink shader on the GPU and draws the result on top. \
        Nothing is recorded or saved.

        Allow Paperink in System Settings › Privacy & Security › Screen & System Audio Recording, \
        then quit and reopen Paperink. Lite mode works without this permission.
        """
        alert.addButton(withTitle: "Open System Settings")
        alert.addButton(withTitle: "Use Lite mode")
        alert.addButton(withTitle: "Cancel")
        NSApp.activate(ignoringOtherApps: true)
        switch alert.runModal() {
        case .alertFirstButtonReturn:
            NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")!)
        case .alertSecondButtonReturn:
            settings.mode = .lite
            settings.enabled = true
        default: break
        }
    }
}
