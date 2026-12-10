import Carbon.HIToolbox
import ServiceManagement
import SwiftUI

struct GeneralView: View {
    @ObservedObject var s = Settings.shared
    @ObservedObject var hotKeys = HotKeyCenter.shared
    @State private var loginStatus = SMAppService.mainApp.status
    @State private var loginError: String?

    var body: some View {
        Form {
            Section {
                Toggle(isOn: $s.enabled) {
                    Text("E-ink filter")
                    Text(s.hotKey.isSet ? "\(s.hotKey.display) turns it on or off from anywhere."
                                         : "Set a shortcut below to turn it on or off from anywhere.")
                }
                .toggleStyle(.switch)
            }

            Section("Startup") {
                Toggle(isOn: Binding(get: { loginStatus == .enabled || loginStatus == .requiresApproval },
                                     set: setLaunchAtLogin)) {
                    Text("Launch at login")
                    Text("Start Paperink in the menu bar when you log in.")
                }
                if loginStatus == .requiresApproval {
                    HStack {
                        Label("macOS needs your approval in Login Items.", systemImage: "exclamationmark.triangle.fill")
                            .foregroundStyle(.orange)
                        Spacer()
                        Button("Open Login Items") { SMAppService.openSystemSettingsLoginItems() }
                    }
                    .font(.callout)
                }
                if let loginError {
                    Text(loginError).font(.callout).foregroundStyle(.red)
                }
            }

            Section {
                LabeledContent {
                    HStack(spacing: 8) {
                        ShortcutRecorder(s: s)
                        Button("Reset") { s.hotKey = .default }
                            .disabled(s.hotKey == .default)
                            .help("Back to ⌃⌥⌘E")
                    }
                } label: {
                    Text("Turn filter on or off")
                    Text("Click the shortcut, then press new keys. ⌫ clears it, Esc cancels.")
                }
                if hotKeys.conflict {
                    Label("\(s.hotKey.display) is already used by another app. Pick a different shortcut.",
                          systemImage: "exclamationmark.triangle.fill")
                        .font(.callout).foregroundStyle(.orange)
                }
            } header: {
                Text("Keyboard Shortcut")
            }

            ScheduleSection(s: s)
        }
        .formStyle(.grouped)
        .onAppear { loginStatus = SMAppService.mainApp.status }
    }

    private func setLaunchAtLogin(_ on: Bool) {
        loginError = nil
        do {
            if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
        } catch {
            loginError = "Couldn't change the login item: \(error.localizedDescription)"
        }
        loginStatus = SMAppService.mainApp.status
    }
}

// MARK: - Shortcut recorder

struct ShortcutRecorder: View {
    @ObservedObject var s: Settings
    @State private var recording = false
    @State private var monitor: Any?
    @State private var message: String?

    var body: some View {
        VStack(alignment: .trailing, spacing: 4) {
            Button(action: { recording ? stop() : start() }) {
                Text(recording ? "Type shortcut…" : s.hotKey.display)
                    .font(.system(.body, design: .rounded).weight(.medium))
                    .frame(minWidth: 110)
            }
            .buttonStyle(.bordered)
            .tint(recording ? .accentColor : nil)
            .help(recording ? "Press the new shortcut. Esc cancels." : "Click to change")
            if let message {
                Text(message).font(.caption).foregroundStyle(.orange)
            }
        }
        .onDisappear(perform: stop)
    }

    private func start() {
        message = nil
        recording = true
        HotKeyCenter.shared.pause()
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            switch Int(event.keyCode) {
            case kVK_Escape:
                stop()
            case kVK_Delete:
                stop()
                s.hotKey = .none
            default:
                switch HotKeyCombo.from(event) {
                case .failure(let err):
                    message = err.message           // keep recording
                case .success(let combo):
                    stop()
                    if HotKeyCenter.shared.isAvailable(combo) {
                        s.hotKey = combo
                    } else {
                        message = "\(combo.display) is used by another app."
                    }
                }
            }
            return nil   // swallow the key press
        }
    }

    private func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        guard recording else { return }
        recording = false
        HotKeyCenter.shared.resume()
    }
}

// MARK: - Schedule

struct ScheduleSection: View {
    @ObservedObject var s: Settings

    private var sortedRules: [ScheduleRule] { s.scheduleRules.sorted { $0.minuteOfDay < $1.minuteOfDay } }
    private var activeID: UUID? {
        guard s.scheduleEnabled else { return nil }
        return Scheduler.activeRule(in: s.scheduleRules)?.0.id
    }

    var body: some View {
        Section {
            Toggle(isOn: $s.scheduleEnabled) {
                Text("Change preset on a schedule")
                Text("Every day at each time below. Changes you make by hand last until the next time.")
            }
            if s.scheduleEnabled {
                ForEach(sortedRules) { rule in row(rule) }
                HStack {
                    Button { addRule() } label: { Label("Add Time", systemImage: "plus") }
                    Spacer()
                }
            }
        } header: {
            Text("Schedule")
        }
    }

    private func row(_ rule: ScheduleRule) -> some View {
        HStack(spacing: 10) {
            DatePicker("", selection: timeBinding(rule.id), displayedComponents: .hourAndMinute)
                .labelsHidden()
                .datePickerStyle(.stepperField)
            Image(systemName: "arrow.right").foregroundStyle(.tertiary)
            Picker("", selection: actionBinding(rule.id)) {
                ForEach(s.allPresets, id: \.name) { p in Text(p.name).tag(ScheduleAction.preset(p.name)) }
                if case .preset(let name) = rule.action, !s.allPresets.contains(where: { $0.name == name }) {
                    Text("\(name) (deleted)").tag(rule.action)
                }
                Divider()
                Text("Turn filter off").tag(ScheduleAction.off)
            }
            .labelsHidden()
            .fixedSize()
            Spacer()
            if rule.id == activeID {
                Text("Now")
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 6).padding(.vertical, 2)
                    .background(Capsule().fill(Color.accentColor.opacity(0.15)))
                    .foregroundStyle(Color.accentColor)
                    .help("This entry is the one in effect right now")
            }
            Button { s.scheduleRules.removeAll { $0.id == rule.id } } label: {
                Image(systemName: "minus.circle.fill").foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
            .help("Remove")
        }
    }

    private func timeBinding(_ id: UUID) -> Binding<Date> {
        Binding(
            get: {
                let m = s.scheduleRules.first { $0.id == id }?.minuteOfDay ?? 0
                return Calendar.current.date(bySettingHour: m / 60, minute: m % 60, second: 0, of: Date()) ?? Date()
            },
            set: { date in
                let c = Calendar.current.dateComponents([.hour, .minute], from: date)
                if let i = s.scheduleRules.firstIndex(where: { $0.id == id }) {
                    s.scheduleRules[i].minuteOfDay = (c.hour ?? 0) * 60 + (c.minute ?? 0)
                }
            }
        )
    }

    private func actionBinding(_ id: UUID) -> Binding<ScheduleAction> {
        Binding(
            get: { s.scheduleRules.first { $0.id == id }?.action ?? .off },
            set: { a in
                if let i = s.scheduleRules.firstIndex(where: { $0.id == id }) { s.scheduleRules[i].action = a }
            }
        )
    }

    private func addRule() {
        let last = sortedRules.last?.minuteOfDay ?? 11 * 60
        let minute = (last + 60) % (24 * 60)
        s.scheduleRules.append(ScheduleRule(minuteOfDay: minute, action: .preset(Preset.builtIn[0].name)))
    }
}
