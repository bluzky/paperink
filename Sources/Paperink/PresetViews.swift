import SwiftUI

// MARK: - Preview

/// A small picture of what a preset does: its paper colour and a few colours muted by its
/// saturation and black level, mapped the same way the display filters map them.
struct PresetPreview: View {
    let preset: Preset
    /// Name drawn inside the card in the preset's ink colour; nil for dots only.
    var title: String? = nil
    var emphasized = false
    var custom = false

    private static let samples: [(Double, Double, Double)] = [
        (0.90, 0.28, 0.30), (0.95, 0.72, 0.10), (0.19, 0.64, 0.42), (0.24, 0.48, 0.98),
    ]

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 8).fill(color(1, 1, 1))
            VStack(spacing: 9) {
                HStack(spacing: 5) {
                    ForEach(0..<Self.samples.count, id: \.self) { i in
                        let c = Self.samples[i]
                        Circle().fill(color(c.0, c.1, c.2)).frame(width: 12, height: 12)
                    }
                }
                if let title {
                    HStack(spacing: 3) {
                        if custom { Image(systemName: "person.fill").font(.system(size: 8)) }
                        Text(title.isEmpty ? " " : title)
                            .font(.callout.weight(emphasized ? .semibold : .medium))
                            .lineLimit(1)
                            .truncationMode(.tail)
                    }
                    .foregroundStyle(color(0, 0, 0))
                    .padding(.horizontal, 8)
                }
            }
        }
    }

    /// sRGB in -> what the screen shows: desaturate toward luma, then map 0 -> ink, 1 -> paper.
    private func color(_ r: Double, _ g: Double, _ b: Double) -> Color {
        let p = preset
        let lin = { (c: Double) in c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4) }
        let enc = { (c: Double) in c <= 0.0031308 ? c * 12.92 : 1.055 * pow(c, 1 / 2.4) - 0.055 }
        let (lr, lg, lb) = (lin(r), lin(g), lin(b))
        let y = 0.2126 * lr + 0.7152 * lg + 0.0722 * lb
        let sat = { (c: Double) in enc(y + (c - y) * p.saturation) }
        let top = max(p.paperR, p.paperG, p.paperB, 0.001)
        let map = { (c: Double, paper: Double) -> Double in
            let ink = p.blackLevel * paper / top
            return ink + c * (paper - ink)
        }
        return Color(.sRGB, red: map(sat(lr), p.paperR), green: map(sat(lg), p.paperG),
                     blue: map(sat(lb), p.paperB))
    }
}

// MARK: - Card

enum PresetAction { case apply, duplicate, rename, update, delete }

struct PresetCard: View {
    let preset: Preset
    let selected: Bool
    let isCustom: Bool
    let perform: (PresetAction) -> Void
    @State private var hovering = false

    var body: some View {
        VStack(spacing: 0) {
            PresetPreview(preset: preset, title: preset.name, emphasized: selected, custom: isCustom)
                .frame(height: 72)
                .overlay {
                    RoundedRectangle(cornerRadius: 8)
                        .strokeBorder(selected ? Color.accentColor : Color.primary.opacity(hovering ? 0.3 : 0.12),
                                      lineWidth: selected ? 2.5 : 1)
                }
                .overlay(alignment: .topTrailing) {
                    if hovering {
                        Menu { menuItems } label: {
                            Image(systemName: "ellipsis.circle.fill")
                                .symbolRenderingMode(.palette)
                                .foregroundStyle(.white, .black.opacity(0.45))
                                .font(.system(size: 15))
                        }
                        .menuStyle(.borderlessButton)
                        .menuIndicator(.hidden)
                        .fixedSize()
                        .padding(5)
                        .help("More")
                    }
                }
        }
        .contentShape(Rectangle())
        .onTapGesture { perform(.apply) }
        .onHover { hovering = $0 }
        .contextMenu { menuItems }
        .help(preset.note ?? preset.name)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(preset.name) preset")
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { perform(.apply) }
    }

    @ViewBuilder private var menuItems: some View {
        Button("Apply") { perform(.apply) }
        Button("Duplicate…") { perform(.duplicate) }
        if isCustom {
            Button("Rename…") { perform(.rename) }
            Button("Update to Current Settings") { perform(.update) }
            Divider()
            Button("Delete…", role: .destructive) { perform(.delete) }
        }
    }
}

// MARK: - Gallery

enum PresetSheet: Identifiable {
    case new(Preset)            // save these values as a new preset
    case rename(Preset)

    var id: String {
        switch self {
        case .new(let p): return "new-\(p.name)"
        case .rename(let p): return "rename-\(p.name)"
        }
    }
}

struct PresetGallery: View {
    @ObservedObject var s: Settings
    @State private var sheet: PresetSheet?
    @State private var deleting: Preset?

    private let columns = [GridItem(.adaptive(minimum: 96, maximum: 120), spacing: 12)]

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("Presets").font(.headline)
                Spacer()
                Button(action: newFromCurrent) {
                    Label("New Preset", systemImage: "plus")
                }
                .help("Save the current settings as a new preset")
            }
            grid(Preset.builtIn)
            if !s.customPresets.isEmpty {
                Text("My Presets").font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
                grid(s.customPresets)
            }
            status
        }
        .padding(.vertical, 4)
        .sheet(item: $sheet) { PresetNameSheet(mode: $0, s: s) }
        .confirmationDialog("Delete “\(deleting?.name ?? "")”?", isPresented: Binding(
            get: { deleting != nil }, set: { if !$0 { deleting = nil } })
        ) {
            Button("Delete", role: .destructive) {
                if let p = deleting { s.deleteCustomPreset(named: p.name) }
            }
        } message: {
            Text("This can't be undone. Your current settings stay as they are.")
        }
    }

    /// Opens the "New Preset" sheet with the current settings.
    private func newFromCurrent() { sheet = .new(s.snapshot(named: suggestedName(from: s.basePreset?.name))) }

    private func grid(_ presets: [Preset]) -> some View {
        let current = s.currentPreset?.name
        return LazyVGrid(columns: columns, alignment: .leading, spacing: 12) {
            ForEach(presets, id: \.name) { p in
                PresetCard(preset: p, selected: p.name == current, isCustom: s.isCustom(p.name)) { action in
                    handle(action, p)
                }
            }
        }
    }

    private func handle(_ action: PresetAction, _ p: Preset) {
        switch action {
        case .apply: s.apply(p)
        case .duplicate: sheet = .new(Preset(copying: p, name: suggestedName(from: p.name)))
        case .rename: sheet = .rename(p)
        case .update: s.updatePreset(p.name)
        case .delete: deleting = p
        }
    }

    /// Line under the grid: what's active, or what changed and how to keep it.
    @ViewBuilder private var status: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            if let cur = s.currentPreset {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.accentColor)
                Text(cur.note ?? "Your preset “\(cur.name)”.")
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
            } else {
                Image(systemName: "slider.horizontal.3").foregroundStyle(.orange)
                Text(s.basePreset.map { "Modified from “\($0.name)”" } ?? "Unsaved settings")
                    .foregroundStyle(.secondary)
                Spacer(minLength: 0)
                if let base = s.basePreset {
                    Button("Revert") { s.apply(base) }
                    if s.isCustom(base.name) {
                        Button("Update “\(base.name)”") { s.updatePreset(base.name) }
                    }
                }
                Button("Save as New…", action: newFromCurrent)
                    .buttonStyle(.borderedProminent)
            }
        }
        .font(.callout)
        .controlSize(.small)
    }

    private func suggestedName(from base: String?) -> String {
        let stem = base.map { "\($0) copy" } ?? "My preset"
        if s.nameProblem(stem) == nil { return stem }
        for i in 2... where s.nameProblem("\(stem) \(i)") == nil { return "\(stem) \(i)" }
        return stem
    }
}

extension Preset {
    init(copying p: Preset, name: String) {
        self = p
        self.name = name
        self.note = nil
    }
}

// MARK: - Name sheet (new, duplicate, rename)

struct PresetNameSheet: View {
    let mode: PresetSheet
    @ObservedObject var s: Settings
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @FocusState private var focused: Bool

    private var preset: Preset {
        switch mode { case .new(let p), .rename(let p): return p }
    }
    private var isRename: Bool { if case .rename = mode { return true } else { return false } }
    private var problem: String? { s.nameProblem(name, renaming: isRename ? preset.name : nil) }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(isRename ? "Rename Preset" : "New Preset").font(.headline)
            HStack(alignment: .top, spacing: 14) {
                PresetPreview(preset: preset, title: name.trimmingCharacters(in: .whitespaces))
                    .frame(width: 120, height: 72)
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(.primary.opacity(0.12)))
                VStack(alignment: .leading, spacing: 6) {
                    TextField("Name", text: $name)
                        .textFieldStyle(.roundedBorder)
                        .focused($focused)
                        .onSubmit(commit)
                    Text(problem ?? summary)
                        .font(.caption)
                        .foregroundStyle(problem == nil || name.isEmpty ? Color.secondary : Color.red)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            HStack {
                Spacer()
                Button("Cancel", role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                Button(isRename ? "Rename" : "Create", action: commit)
                    .keyboardShortcut(.defaultAction)
                    .disabled(problem != nil)
            }
        }
        .padding(20)
        .frame(width: 380)
        .onAppear { name = preset.name; focused = true }
    }

    private var summary: String {
        String(format: "Saturation %.0f%% · Black %.2f · Paper #%02X%02X%02X · Grain %.2f at %.0f%%",
               preset.saturation * 100, preset.blackLevel,
               Int((preset.paperR * 255).rounded()), Int((preset.paperG * 255).rounded()),
               Int((preset.paperB * 255).rounded()), preset.grain, preset.grainDensity * 100)
    }

    private func commit() {
        guard problem == nil else { return }
        if isRename { s.renamePreset(preset.name, to: name) } else { s.addPreset(preset, named: name) }
        dismiss()
    }
}
