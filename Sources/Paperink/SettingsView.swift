import SwiftUI

struct SettingsView: View {
    var body: some View {
        TabView {
            GeneralView()
                .tabItem { Label("General", systemImage: "gearshape") }
            AppearanceView()
                .tabItem { Label("Appearance", systemImage: "paintpalette") }
            AboutView()
                .tabItem { Label("About", systemImage: "info.circle") }
        }
        .frame(width: 560, height: 600)
        .padding(.top, 8)
    }
}

struct AppearanceView: View {
    @ObservedObject var s = Settings.shared

    var body: some View {
        Form {
            Section {
                PresetGallery(s: s)
            }

            Section("Paper") {
                slider("Saturation", $s.saturation, 0...1, "%.0f%%", 100)
                LabeledContent("Paper colour") {
                    HStack(spacing: 6) {
                        ForEach(paperSwatches, id: \.self) { hex in swatch(hex) }
                        Divider().frame(height: 18)
                        ColorPicker("", selection: paperBinding, supportsOpacity: false).labelsHidden()
                    }
                }
                slider("Black level", $s.blackLevel, 0...0.3, "%.2f")
            }

            Section {
                slider("Grain intensity", $s.grain, 0...0.25, "%.2f")
                slider("Grain density", $s.grainDensity, 0.5...2, "%.0f%%", 100)
            } header: {
                Text("Texture")
            } footer: {
                Text("Saturation uses the macOS grayscale colour filter at partial strength. Paper colour and black level remap the display's output curves. Grain is a click-through layer. No lag, no permissions.")
                    .font(.caption).foregroundStyle(.secondary)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .formStyle(.grouped)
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

    private func swatch(_ hex: UInt32) -> some View {
        let c = Color(.sRGB, red: Double((hex >> 16) & 0xFF) / 255,
                      green: Double((hex >> 8) & 0xFF) / 255, blue: Double(hex & 0xFF) / 255)
        let selected = s.isPaper(hex: hex)
        return Button { s.setPaper(hex: hex) } label: {
            Circle().fill(c)
                .overlay(Circle().strokeBorder(selected ? Color.accentColor : Color.black.opacity(0.15),
                                               lineWidth: selected ? 2 : 1))
                .frame(width: 20, height: 20)
        }
        .buttonStyle(.plain)
        .help(String(format: "#%06X", hex))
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
