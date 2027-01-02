import Foundation
import ProjectionsExtractor
import ProjectionsSwiftAPI
import Testing

/// The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's API convention composed on top of
/// the built-in's default composition, through the public library alone, without changing the built-in. Its stage is
/// the example the README's "Extending" section shows.
@Suite struct ExtendTests {
    /// The ID of the underscored method the graphs gain.
    static let underscored = "swift:Ledger.Ledger._debugDump()"

    /// The team's convention: a declaration whose name starts with an underscore is the package's own, though public.
    static func underscoredStage() -> Stage<SwiftAPI.Database> {
        Stage("underscored") { database in
            SwiftAPI.retainSymbols(&database.graphs) { !SwiftAPI.declaredName($0).hasPrefix("_") }
        }
    }

    /// The convention on top of the built-in.
    static func compose(_ options: Options) throws -> Pipeline<SwiftAPI.Database> {
        try SwiftAPI.defaults(options).before(SwiftAPI.stageDeclarations, underscoredStage())
    }

    @Test func aTeamsAPIConventionComposesOnTheDefault() throws {
        let graphs = [("Ledger.symbols.json", try ExtensionFixtures.graph())]
        let builtIn = try ExtensionFixtures.extraction(graphs, SwiftAPI.defaults)
        let extended = try ExtensionFixtures.extraction(graphs, ExtendTests.compose)
        // The built-in shows the underscored method; the convention leaves it out, and what refers to it.
        let entities = ExtensionFixtures.items(builtIn, "entities")
        #expect(entities[ExtendTests.underscored] != nil)
        #expect(ExtensionFixtures.items(extended, "entities")[ExtendTests.underscored] == nil)
        // Everything else is as the built-in draws it.
        #expect(
            ExtensionFixtures.items(extended, "entities")
                == ExtensionFixtures.without(ExtendTests.underscored, entities))
        #expect(
            ExtensionFixtures.items(extended, "relationships")
                == ExtensionFixtures.without(ExtendTests.underscored, ExtensionFixtures.items(builtIn, "relationships"))
        )
    }
}
