// swift-tools-version:5.9
// nxaiTick for Swift: the chart core and the simulator through their C ABI.
//
// Link the native libraries with: swift build -Xlinker -L<dir> -Xlinker -rpath -Xlinker <dir>
// (see README.md).
import PackageDescription

let package = Package(
    name: "NxaiTick",
    platforms: [.macOS(.v13), .iOS(.v16)],
    products: [
        .library(name: "NxaiTick", targets: ["NxaiTick"]),
        .library(name: "NxaiTickCG", targets: ["NxaiTickCG"]),
        .executable(name: "nxt-conformance", targets: ["nxt-conformance"]),
        .executable(name: "nxt-render", targets: ["nxt-render"]),
        .executable(name: "quickstart", targets: ["quickstart"]),
    ],
    targets: [
        .systemLibrary(name: "CNxaiTick", path: "Sources/CNxaiTick"),
        .target(name: "NxaiTick", dependencies: ["CNxaiTick"]),
        .target(name: "NxaiTickCG", dependencies: ["NxaiTick"]),
        .executableTarget(name: "nxt-conformance", dependencies: ["NxaiTick"]),
        .executableTarget(name: "nxt-render", dependencies: ["NxaiTick", "NxaiTickCG"]),
        .executableTarget(name: "quickstart", dependencies: ["NxaiTick"]),
        .testTarget(name: "NxaiTickTests", dependencies: ["NxaiTick", "NxaiTickCG"]),
    ]
)
