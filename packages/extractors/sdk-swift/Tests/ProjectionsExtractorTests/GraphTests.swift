import Testing

@testable import ProjectionsExtractor
@testable import ProjectionsExtractorTesting

@Suite(.watched) struct GraphTests {
    @Test func keepsItemsOnceByIDInOrder() throws {
        var graph = Graph(reserved: ["table"])
        try graph.add(Entity(id: "table:b", kind: "table", label: "B"))
        try graph.add(Entity(id: "table:a", kind: "table", label: "A"))
        try graph.add(Entity(id: "table:a", kind: "table", label: "again"))
        #expect(throws: ProtocolError.self) { try graph.add(Entity(id: "table:c", kind: "table", label: " ")) }
        try graph.draw(Entity(id: "acme:cache", kind: "cache", label: "Cache"))
        // A key that starts with a combining mark: the colon before it still separates the namespace.
        var marked = Graph()
        try marked.draw(Entity(id: try ExtensionNamespace("acme").id("\u{301}cache"), kind: "cache", label: "Cache"))
        #expect(throws: ProtocolError.self) { try graph.draw(Entity(id: "table:c", kind: "table", label: "C")) }
        #expect(throws: ProtocolError.self) { try graph.draw(Entity(id: "Acme:c", kind: "k", label: "C")) }
        let id = try graph.connect("uses", from: "acme:cache", to: "table:a")
        #expect(id == "uses:acme:cache->table:a")
        #expect(throws: ProtocolError.self) {
            try graph.connect(Relationship(id: id, kind: "uses", from: "x", to: "y"))
        }
        let extraction = graph.extraction()
        #expect(extraction.entities.map(\.id) == ["acme:cache", "table:a", "table:b"])
        #expect(extraction.entities[1].label == "A")
    }

    @Test func composesAPipelineByName() throws {
        let stage = { (name: String) in Stage<[String]>(name) { $0.append(name) } }
        let pipeline = try Pipeline([stage("read"), stage("draw")]).after("read", stage("mine"))
        #expect(pipeline.names == ["read", "mine", "draw"])
        #expect(throws: ProtocolError.self) { try pipeline.before("gone", stage("x")) }
        #expect(throws: ProtocolError.self) { try pipeline.replacing("draw", with: stage("read")) }
    }

    @Test func checksThatAnExtensionKeepsTheBuiltInsItems() throws {
        let builtIn = Extraction(entities: [Entity(id: "api", kind: "service", label: "API")])
        let extended = Extraction(
            entities: builtIn.entities + [Entity(id: "acme:cache", kind: "cache", label: "Cache")])
        #expect(try Preservation.compose(builtIn: { builtIn }, extend: { extended }).added == ["acme:cache"])
        let changed = Extraction(entities: [Entity(id: "api", kind: "service", label: "Changed")])
        #expect {
            try Preservation.compose(builtIn: { builtIn }, extend: { changed })
        } throws: { error in
            (error as? PreservationError)?.message == "The extension changed built-in item api"
        }
    }
}
