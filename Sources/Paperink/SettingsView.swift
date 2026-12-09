import SwiftUI

struct SettingsView: View {
    @ObservedObject var s = Settings.shared

    var body: some View {
        Form {
            Section {
                Toggle("Filter on", isOn: $s.enabled)
                Picker("Mode", selection: $s.mode) {
                    ForEach(FilterMode.allCases) { Text($0.title).tag($0) }
                }
                HStack {
                    Text("Preset")
                    Spacer()
                    ForEach(Preset.all, id: \.name) { p in
                        Button(p.name) { s.apply(p) }
                    }
                }
            } footer: {
                Text(s.mode == .full
                     ? "Full mode runs every control below. Needs Screen Recording; adds about a frame of lag."
                     : "Lite mode only uses black level, paper colour and grain. No lag, no permission.")
                    .font(.caption).foregroundStyle(.secondary)
            }

            Section("Colour") {
                slider("Saturation", $s.saturation, 0...1, "%.0f%%", 100)
                ColorPicker("Paper white", selection: paperBinding, supportsOpacity: false)
                slider("Black level", $s.blackLevel, 0...0.4, "%.2f")
                slider("Contrast curve", $s.contrastCurve, 0...1, "%.2f")
            }

            Section("Panel") {
                slider("Levels per channel", $s.levels, 2...64, "%.0f")
                slider("Dither", $s.dither, 0...1, "%.2f")
                slider("Paper grain", $s.grain, 0...0.25, "%.2f")
                Toggle("Coarse colour layer (2×2 chroma)", isOn: $s.coarseColor)
            }
        }
        .formStyle(.grouped)
        .frame(width: 440)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func slider(_ title: String, _ value: Binding<Double>, _ range: ClosedRange<Double>,
                        _ fmt: String, _ mult: Double = 1) -> some View {
        LabeledContent(title) {
            HStack {
                Slider(value: value, in: range)
                Text(String(format: fmt, value.wrappedValue * mult))
                    .monospacedDigit().frame(width: 44, alignment: .trailing)
            }
        }
    }

    private var paperBinding: Binding<Color> {
        Binding(
            get: { Color(.sRGB, red: s.paperR, green: s.paperG, blue: s.paperB) },
            set: { c in
                guard let ns = NSColor(c).usingColorSpace(.sRGB) else { return }
                s.paperR = ns.redComponent; s.paperG = ns.greenComponent; s.paperB = ns.blueComponent
            }
        )
    }
}
