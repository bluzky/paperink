// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "Paperink",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(
            name: "Paperink",
            path: "Sources/Paperink",
            swiftSettings: [.swiftLanguageMode(.v5)]
        )
    ]
)
