import Foundation
import ProjectionsExtractor
import Testing

@testable import ProjectionsSwiftAPI

/// swift-public-api's output, pinned: the extraction (or failure) it writes for each fixture and input, byte for byte as
/// the Rust built-in wrote it, so a change to how it is built can prove its output unchanged.
@Suite struct OutputTests {
    /// Pins what extracting `root` with `inputs` writes: the extraction as `<name>.json`, or the failure as `<name>.txt`.
    func check(_ name: String, _ root: String, _ inputs: JSONObject) throws {
        let goldens = Fixtures.root.appendingPathComponent("goldens").path
        let ran = run(try request(root: root, inputs: inputs))
        if ran.document["failure"].isNull {
            try golden((goldens as NSString).appendingPathComponent("\(name).json"), extraction: ran)
        } else {
            try golden((goldens as NSString).appendingPathComponent("\(name).txt"), try ran.failureText + "\n")
        }
    }

    @Test func theOutputIsPinned() throws {
        let scratch = try Scratch()
        try scratch.copy(try Fixtures.path("compatibility"), to: "compatibility")
        let compatibility = (scratch.path as NSString).appendingPathComponent("compatibility")
        for side in ["before", "after"] {
            try check(side, compatibility, ["symbolGraphPath": .string("\(side).symbols")])
            try check(
                "\(side)-ledger", compatibility, ["symbolGraphPath": .string("\(side).symbols"), "modules": ["Ledger"]])
        }
        try check("after-unknown-module", compatibility, ["symbolGraphPath": "after.symbols", "modules": ["Missing"]])
        try check("graphs-missing", compatibility, ["symbolGraphPath": "exported.symbols"])
        try check("graphs-none", compatibility, ["symbolGraphPath": "after"])
        try check("untrusted", (compatibility as NSString).appendingPathComponent("after"), [:])
        try check("manifest-missing", compatibility, ["packagePath": "Packages/Ledger"])

        try scratch.copy(try Fixtures.path("constrained-extensions"), to: "constrained-extensions")
        let constrained = (scratch.path as NSString).appendingPathComponent("constrained-extensions")
        try check("constrained", constrained, ["symbolGraphPath": "package.symbols"])
        try check("constrained-repro", constrained, ["symbolGraphPath": "package.symbols", "modules": ["Repro"]])

        try scratch.write("broken/graphs/Broken.symbols.json", "{\"module\": ")
        let broken = (scratch.path as NSString).appendingPathComponent("broken")
        try check("not-json", broken, ["symbolGraphPath": "graphs"])
        try scratch.write(
            "broken/future/Future.symbols.json",
            "{\"metadata\": {\"formatVersion\": {\"major\": 1, \"minor\": 0, \"patch\": 0}}, \"module\": {\"name\": \"Future\"}, \"symbols\": [], \"relationships\": []}"
        )
        try check("future-format", broken, ["symbolGraphPath": "future"])
    }
}
