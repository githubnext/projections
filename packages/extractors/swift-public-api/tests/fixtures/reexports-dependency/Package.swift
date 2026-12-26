// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Dependency",
    products: [
        .library(name: "DepKit", targets: ["DepKit"]),
        .library(name: "DateExtras", targets: ["DateExtras"]),
    ],
    targets: [.target(name: "DepKit"), .target(name: "DateExtras")]
)
