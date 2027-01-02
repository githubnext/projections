import Foundation
import ProjectionsExtractor

@testable import ProjectionsSwiftAPI

/// The graphs and extractions the extension tests compose on, built with the library's internals, so the
/// conformance test itself uses the library only as an extension does.
enum ExtensionFixtures {
    /// A fixture's symbol graph, by its path under the swift-public-api fixtures.
    static func fixture(_ path: String) throws -> JSONValue {
        try JSONValue.parse(try Data(contentsOf: Fixtures.root.appendingPathComponent(path)))
    }

    /// The `Ledger` module's symbol graph from the compatibility fixture, with a public `Ledger._debugDump()` method
    /// beside `Ledger.record(_:)`.
    static func graph() throws -> JSONValue {
        let graph = try fixture("compatibility/after.symbols/Ledger.symbols.json")
        guard let record = graph["symbols"].items.first(where: { $0["pathComponents"] == ["Ledger", "record(_:)"] }),
            let usr = record["identifier"]["precise"].stringValue,
            let membership = graph["relationships"].items.first(where: {
                $0["source"].isString(usr) && $0["kind"].isString("memberOf")
            })
        else { throw Unexpected("The fixture has no Ledger.record(_:)") }
        let dump = record.setting("identifier", record["identifier"].setting("precise", "s:6Ledger0A0C10_debugDumpyyF"))
            .setting("pathComponents", ["Ledger", "_debugDump()"]).setting("names", ["title": "_debugDump()"])
            .setting(
                "declarationFragments",
                [
                    ["kind": "keyword", "spelling": "func"], ["kind": "text", "spelling": " "],
                    ["kind": "identifier", "spelling": "_debugDump"], ["kind": "text", "spelling": "()"],
                ]
            ).setting("functionSignature", [:])
        return graph.setting("symbols", .array(graph["symbols"].items + [dump])).setting(
            "relationships",
            .array(graph["relationships"].items + [membership.setting("source", "s:6Ledger0A0C10_debugDumpyyF")]))
    }

    /// The extraction `compose` makes of `graphs` (file name and graph).
    static func extraction(
        _ graphs: [(String, JSONValue)], _ compose: @escaping (Options) throws -> Pipeline<SwiftAPI.Database>
    ) throws -> JSONValue {
        let scratch = try Scratch()
        for (name, graph) in graphs {
            try scratch.write("graphs/\(name)", graph.json)
        }
        return try run(try request(root: scratch.path, inputs: ["symbolGraphPath": "graphs"]), compose).extraction
    }

    /// The items of `kind` by ID.
    static func items(_ extraction: JSONValue, _ kind: String) -> [String: JSONValue] {
        Dictionary(uniqueKeysWithValues: extraction[kind].items.map { ($0["id"].stringValue ?? "", $0) })
    }

    /// The items of `extraction` of `kind` that neither come from nor go to `id`.
    static func without(_ id: String, _ items: [String: JSONValue]) -> [String: JSONValue] {
        items.filter { !$0.value["from"].isString(id) && !$0.value["to"].isString(id) && $0.key != id }
    }
}
