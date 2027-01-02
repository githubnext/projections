import Foundation
import ProjectionsExtractor
import Testing

@testable import ProjectionsSwiftAPI

/// What a convention composed on the built-in can rely on, and what its composition is checked for, through the
/// library's internals where a test needs them to build its graphs.
@Suite struct ConventionTests {
    @Test func aCompositionNamingAStageItLacksFails() throws {
        let scratch = try Scratch()
        let ran = run(try request(root: scratch.path, inputs: [:], files: [])) { options in
            try SwiftAPI.defaults(options).after("symbols", ExtendTests.underscoredStage())
        }
        #expect(
            ran.log.contains("a stage after `symbols`")
                && ran.log.contains(
                    "swift-public-api/graphs, swift-public-api/re-exports, swift-public-api/declarations"),
            "\(ran.log)")
    }

    @Test func aMissingStageFailsTheCompositionBeforeAnEarlierStageThatFails() throws {
        let scratch = try Scratch()
        let ran = run(try request(root: scratch.path, inputs: [:], files: [])) { options in
            try SwiftAPI.defaults(options)
                .before(
                    SwiftAPI.stageGraphs,
                    Stage("fails") { _ in throw Unexpected("an earlier stage failed") }
                )
                .after("symbols", ExtendTests.underscoredStage())
        }
        #expect(ran.log.contains("a stage after `symbols`, which it doesn't have"), "\(ran.log)")
        #expect(!ran.log.contains("an earlier stage failed"), "\(ran.log)")
    }

    @Test func theFirstMissingStageIsReportedAndCannotBeLeftOut() throws {
        let composition = { (options: Options) in
            try SwiftAPI.defaults(options)
                .replacing("nope", with: Stage("mine") { _ in })
                .without("missing nope")
                .before("also-nope", [])
        }
        #expect {
            _ = try composition(Options())
        } throws: { error in
            "\(error)".contains("a stage in place of `nope`, which it doesn't have")
                && !"\(error)".contains("missing nope")
        }
    }

    @Test func aConventionReadsTheDeclaredNameNotTheQualifiedTitle() throws {
        // A typealias's title is qualified (`Box.Element`): underscored as `Box._Storage`, the convention still finds
        // it.
        let graph = try ExtensionFixtures.fixture("constrained-extensions/package.symbols/Repro.symbols.json")
        var aliased = false
        let symbols = graph["symbols"].items.map { symbol in
            guard !aliased, symbol["kind"]["identifier"].isString("swift.typealias") else { return symbol }
            aliased = true
            return symbol.setting("pathComponents", ["Box", "_Storage"]).setting(
                "names", symbol["names"].setting("title", "Box._Storage"))
        }
        let graphs = [("Repro.symbols.json", graph.setting("symbols", .array(symbols)))]
        let builtIn = try ExtensionFixtures.extraction(graphs, SwiftAPI.defaults)
        let extended = try ExtensionFixtures.extraction(graphs, ExtendTests.compose)
        #expect(ExtensionFixtures.items(builtIn, "entities").keys.contains { $0.contains("_Storage") })
        #expect(!ExtensionFixtures.items(extended, "entities").keys.contains { $0.contains("_Storage") })
    }

    @Test func leavingARequirementOutLeavesOutItsDefaultImplementation() throws {
        // `Account.post(_:)` is a requirement with a default implementation; without the requirement, the default
        // implementation must not stand in its place.
        let requirement = "s:6Ledger7AccountP4postyyAA5EntryVKF"
        let graphs = [
            ("Ledger.symbols.json", try ExtensionFixtures.fixture("compatibility/after.symbols/Ledger.symbols.json")),
            (
                "LedgerCore.symbols.json",
                try ExtensionFixtures.fixture("compatibility/after.symbols/LedgerCore.symbols.json")
            ),
        ]
        let builtIn = ExtensionFixtures.items(try ExtensionFixtures.extraction(graphs, SwiftAPI.defaults), "entities")
        let extended = ExtensionFixtures.items(
            try ExtensionFixtures.extraction(graphs) { options in
                try SwiftAPI.defaults(options).before(
                    SwiftAPI.stageDeclarations,
                    Stage("requirement") { database in
                        SwiftAPI.retainSymbols(&database.graphs) { !$0["identifier"]["precise"].isString(requirement) }
                    })
            }, "entities")
        #expect(builtIn["swift:Ledger.Account.post(_:)"] != nil)
        #expect(!extended.keys.contains { $0.hasPrefix("swift:Ledger.Account.post") })
        #expect(extended["swift:Ledger.Account.id"] != nil)
    }

    @Test func whatIsLeftOutIsLeftOutOfEveryGraph() {
        // A symbol rejected in one graph is gone from another's relationships, and so are the members that need it.
        var graphs: [JSONValue] = [
            ["symbols": [["identifier": ["precise": "s:A"], "pathComponents": ["_Hidden"]]], "relationships": []],
            [
                "symbols": [
                    ["identifier": ["precise": "s:B"], "pathComponents": ["_Hidden", "member"]],
                    ["identifier": ["precise": "s:C"], "pathComponents": ["Visible"]],
                ],
                "relationships": [
                    ["kind": "memberOf", "source": "s:B", "target": "s:A", "targetFallback": "_Hidden"],
                    ["kind": "conformsTo", "source": "s:C", "target": "s:A", "targetFallback": "_Hidden"],
                    ["kind": "conformsTo", "source": "s:C", "target": "s:SQ", "targetFallback": "Swift.Equatable"],
                ],
            ],
        ]
        SwiftAPI.retainSymbols(&graphs) { !SwiftAPI.declaredName($0).hasPrefix("_") }
        #expect(graphs[0]["symbols"] == [])
        #expect(graphs[1]["symbols"] == [["identifier": ["precise": "s:C"], "pathComponents": ["Visible"]]])
        #expect(
            graphs[1]["relationships"] == [
                ["kind": "conformsTo", "source": "s:C", "target": "s:SQ", "targetFallback": "Swift.Equatable"]
            ])
    }

    @Test func theGraphsStageRejectsWhatTheInputsReject() throws {
        // The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.
        let scratch = try Scratch()
        let cases: [(String, Graphs, [String]?, JSONObject)] = [
            ("", .dumped(swift: "swift", scratch: nil), nil, ["packagePath": ""]),
            (".", .imported(" "), nil, ["symbolGraphPath": " "]),
            (".", .imported("nope"), ["Ledger", ""], ["symbolGraphPath": "nope", "modules": ["Ledger", ""]]),
            ("nope", .dumped(swift: "", scratch: nil), nil, ["packagePath": "nope", "swiftPath": ""]),
            (".", .dumped(swift: "swift", scratch: ""), nil, ["scratchPath": ""]),
            // A declared path separates its folders with `/` alone, on every system.
            ("Packages\\Ledger", .dumped(swift: "swift", scratch: nil), nil, ["packagePath": "Packages\\Ledger"]),
            (".", .imported("graphs\\out"), nil, ["symbolGraphPath": "graphs\\out"]),
        ]
        for (package, graphs, modules, inputs) in cases {
            let byHand = run(try request(root: scratch.path, inputs: ["symbolGraphPath": "graphs"], files: [])) { _ in
                try Pipeline([
                    SwiftAPI.graphs(package: package, graphs: graphs, modules: modules), SwiftAPI.declarations(),
                ])
            }
            let fromInputs: (summary: String, first: Diagnostic?)
            do {
                _ = try Options(definition: ["inputs": .object(inputs)])
                throw Unexpected("\(inputs) is valid")
            } catch let failure as ExtractorFailure {
                fromInputs = (failure.summary, failure.first)
            }
            let (summary, first) = try byHand.failure
            #expect(summary == fromInputs.summary, "\(inputs)")
            #expect(first == fromInputs.first, "\(inputs)")
        }
        let backslash = #expect(throws: ExtractorFailure.self) {
            try Options(definition: ["inputs": ["packagePath": "Packages\\Ledger"]])
        }
        #expect(
            backslash?.first?.message == "Use / to separate the folders of a declared path, not \\: Packages\\Ledger")
    }
}
