import SwiftUI

struct AboutView: View {
    private let repo = URL(string: "https://github.com/bluzky/paperink")!

    private var version: String {
        let info = Bundle.main.infoDictionary
        let short = info?["CFBundleShortVersionString"] as? String ?? "dev"
        let build = info?["CFBundleVersion"] as? String
        return build.map { "Version \(short) (\($0))" } ?? "Version \(short)"
    }

    var body: some View {
        Form {
            Section {
                VStack(spacing: 10) {
                    Image(systemName: "book.pages.fill")
                        .font(.system(size: 52, weight: .light))
                        .foregroundStyle(Color(.sRGB, red: 0.45, green: 0.38, blue: 0.28))
                        .frame(width: 96, height: 96)
                        .background(RoundedRectangle(cornerRadius: 22).fill(Color(.sRGB, red: 0.96, green: 0.945, blue: 0.906)))
                        .overlay(RoundedRectangle(cornerRadius: 22).strokeBorder(.primary.opacity(0.1)))
                    Text("Paperink").font(.title.weight(.semibold))
                    Text(version).font(.callout).foregroundStyle(.secondary).textSelection(.enabled)
                    Text("Makes your whole Mac screen look like colour e-paper: muted colour, warm paper white, soft blacks and a fine grain.")
                        .multilineTextAlignment(.center)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.horizontal, 24)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 12)
            }

            Section {
                HStack {
                    Link(destination: repo) { Label("Source on GitHub", systemImage: "chevron.left.forwardslash.chevron.right") }
                    Spacer()
                    Link(destination: repo.appendingPathComponent("issues")) { Label("Report an Issue", systemImage: "exclamationmark.bubble") }
                }
            }
        }
        .formStyle(.grouped)
    }
}
