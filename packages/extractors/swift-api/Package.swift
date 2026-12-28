// swift-tools-version: 6.4
// The library of the swift-public-api built-in (README.md): the public declarations of a Swift package's modules, with
// their contract facts, from the compiler's symbol graphs, as public stages a team composes its own conventions with.
// Its program, swift-public-api, is the built-in: the library's default composition.
//
// It depends on the Swift extractor SDK (ProjectionsExtractor) and Foundation alone. When the Projections CLI builds
// it, it names its copy of the SDK in PROJECTIONS_SWIFT_SDK; in this repository, the SDK is beside it.
import PackageDescription

let sdk: Package.Dependency =
    if let path = Context.environment["PROJECTIONS_SWIFT_SDK"] {
        .package(name: "projections-swift", path: path)
    } else {
        .package(name: "projections-swift", path: "../sdk-swift")
    }

let package = Package(
    name: "projections-swift-api",
    platforms: [.macOS(.v15)],
    products: [
        .library(name: "ProjectionsSwiftAPI", targets: ["ProjectionsSwiftAPI"]),
        .executable(name: "swift-public-api", targets: ["SwiftPublicAPI"]),
    ],
    dependencies: [sdk],
    targets: [
        .target(
            name: "ProjectionsSwiftAPI",
            dependencies: [.product(name: "ProjectionsExtractor", package: "projections-swift")]
        ),
        .executableTarget(name: "SwiftPublicAPI", dependencies: ["ProjectionsSwiftAPI"]),
        .testTarget(
            name: "ProjectionsSwiftAPITests",
            dependencies: [
                "ProjectionsSwiftAPI",
                .product(name: "ProjectionsExtractor", package: "projections-swift"),
                .product(name: "ProjectionsExtractorTesting", package: "projections-swift"),
            ]
        ),
    ],
    swiftLanguageModes: [.v6]
)
