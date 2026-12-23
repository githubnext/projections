// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Facade",
    products: [.library(name: "Facade", targets: ["Facade"])],
    dependencies: [.package(path: "../../reexports-dependency")],
    targets: [
        .target(name: "Core"),
        .target(name: "Facade", dependencies: ["Core", .product(name: "DepKit", package: "reexports-dependency"), .product(name: "DateExtras", package: "reexports-dependency")]),
    ]
)
