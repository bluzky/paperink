import AppKit
import Combine

/// Turns the paper look on and off: the macOS grayscale filter at partial intensity for
/// desaturation, gamma tables for paper white and black level, and one grain overlay per screen.
final class FilterManager {
    private let settings = Settings.shared
    private var overlays: [PaperOverlay] = []
    private var bag = Set<AnyCancellable>()

    init() {
        settings.$enabled
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.rebuild() }
            .store(in: &bag)

        settings.objectWillChange
            .debounce(for: .milliseconds(16), scheduler: DispatchQueue.main)
            .sink { [weak self] in
                guard let self, self.settings.enabled else { return }
                self.applySystemFilters()
                self.overlays.forEach { $0.update(self.settings) }
            }
            .store(in: &bag)

        NotificationCenter.default.publisher(for: NSApplication.didChangeScreenParametersNotification)
            .merge(with: NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.didWakeNotification))
            .debounce(for: .milliseconds(500), scheduler: DispatchQueue.main)
            .sink { [weak self] _ in self?.rebuild() }
            .store(in: &bag)
    }

    func rebuild() {
        overlays.forEach { $0.stop() }
        overlays.removeAll()
        guard settings.enabled else {
            SystemColorFilter.shared.restore()
            PaperGamma.restore()
            return
        }
        applySystemFilters()
        overlays = NSScreen.screens.map { PaperOverlay(screen: $0, settings: settings) }
    }

    private func applySystemFilters() {
        SystemColorFilter.shared.apply(saturation: settings.saturation)
        PaperGamma.apply(paper: (settings.paperR, settings.paperG, settings.paperB),
                         blackLevel: settings.blackLevel)
    }

    func stopAll() {
        SystemColorFilter.shared.restore()
        PaperGamma.restore()
        overlays.forEach { $0.stop() }
        overlays.removeAll()
    }
}
