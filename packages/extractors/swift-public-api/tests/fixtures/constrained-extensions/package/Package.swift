// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Repro",
    products: [.library(name: "Repro", targets: ["Repro"])],
    targets: [.target(name: "Repro")]
)
