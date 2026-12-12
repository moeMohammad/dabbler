// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "DownloaderCore",
    platforms: [
        .macOS(.v14),
    ],
    products: [
        .library(
            name: "DownloaderCore",
            targets: ["DownloaderCore"]
        ),
    ],
    targets: [
        .binaryTarget(
            name: "DownloaderCoreFFI",
            path: "Binaries/DownloaderCoreFFI.xcframework"
        ),
        .target(
            name: "DownloaderCore",
            dependencies: ["DownloaderCoreFFI"],
            path: "Sources/DownloaderCore",
            linkerSettings: [
                .linkedFramework("SystemConfiguration"),
                .linkedFramework("Security"),
                .linkedLibrary("z"),
                .linkedLibrary("iconv"),
            ]
        ),
        .testTarget(
            name: "DownloaderCoreTests",
            dependencies: ["DownloaderCore"],
            path: "Tests/DownloaderCoreTests"
        ),
    ]
)
