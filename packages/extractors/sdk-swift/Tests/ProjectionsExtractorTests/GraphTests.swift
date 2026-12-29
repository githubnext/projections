import Testing

@testable import ProjectionsExtractor
@testable import ProjectionsExtractorTesting

@Suite(.watched) struct GraphTests {
    @Test func keepsItemsOnceByIDInOrder() throws {
        var graph = Graph(reserved: ["table"])
        try graph.add(Entity(id: "table:b", kind: "table", label: "B"))
        try graph.add(Entity(id: "table:a", kind: "table", label: "A"))
        try graph.add(Entity(id: "table:a", kind: "table", label: "again"))
        #expect(throws: ProtocolError.self) { try graph.add(Entity(id: " ", kind: "table", label: "C")) }
        try graph.add(Entity(id: "table:blank", kind: "table", label: " "))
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
        #expect(extraction.entities.map(\.id) == ["acme:cache", "table:a", "table:b", "table:blank"])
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

    @Test func refusesAnExtensionWhoseItemsTheSchemaRulesOut() throws {
        let builtIn = Extraction(entities: [Entity(id: "api", kind: "service", label: "API")])
        var unknown = Entity(id: "acme:b", kind: "cache", label: "B")
        unknown.unknownFields["colour"] = "red"
        let added: [Entity] = [
            Entity(id: "acme:a", kind: "cache", label: "A", confidence: Confidence(rawValue: "typo")),
            Entity(
                id: "acme:a", kind: "cache", label: "A",
                evidence: [Evidence(kind: "file", source: "a.swift", location: Location(line: 0))]),
            unknown,
        ]
        for entity in added {
            #expect(throws: PreservationError.self, "\(entity)") {
                try Preservation.compose(
                    builtIn: { builtIn }, extend: { Extraction(entities: builtIn.entities + [entity]) })
            }
        }
        var present = builtIn
        present.presence = Presence(rawValue: "typo")
        var unsafe = builtIn
        unsafe.metadata = ["count": .number(JSONNumber(9_007_199_254_740_992))]
        var infinite = builtIn
        infinite.metadata = ["count": try JSONValue.parse("1e400")]
        var deep = builtIn
        deep.metadata = ["deep": (0..<60).reduce(JSONValue.null) { inner, _ in .array([inner]) }]
        var declared: [Extraction] = [present, unsafe, infinite, deep]
        for volatile in [
            Volatile(path: "/data/summary", generated: true), Volatile(path: "/x"),
            Volatile(path: "/data/a~2"), Volatile(path: "/data/a", tolerance: Tolerance(factor: 2)),
        ] {
            var extraction = builtIn
            extraction.volatile = [volatile]
            declared.append(extraction)
        }
        var blank = builtIn
        blank.presentation = [Presentation(field: "")]
        declared.append(blank)
        declared += refusedAsTheEngineRefuses(builtIn)
        for extraction in declared {
            #expect(throws: PreservationError.self, "\(extraction)") {
                try Preservation.compose(builtIn: { builtIn }, extend: { extraction })
            }
        }
        var fine = builtIn
        fine.volatile = [Volatile(path: "/data/~0rows/*", tolerance: Tolerance(spread: "/data/sd", factor: 2))]
        fine.presentation = [Presentation(kinds: ["service"], field: "display")]
        fine.metadata = ["count": .number(JSONNumber(9_007_199_254_740_991))]
        #expect(try Preservation.compose(builtIn: { builtIn }, extend: { fine }).added.isEmpty)
        var generated = builtIn
        generated.volatile = [Volatile(path: "/data/summary", generated: true, basis: "/data/basis")]
        generated.entities.append(
            Entity(
                id: "acme:doc", kind: "doc", label: "Doc",
                data: ["summary": "An API", "basis": ["model": "m1", "input": "api.md"]]))
        #expect(try Preservation.compose(builtIn: { builtIn }, extend: { generated }).added == ["acme:doc"])
    }

    /// Extractions whose declarations the Engine refuses together, or against their items' data.
    func refusedAsTheEngineRefuses(_ builtIn: Extraction) -> [Extraction] {
        let wide = "/data/" + String(repeating: "\u{E9}", count: 510)
        let declarations: [([Volatile], [Presentation])] = [
            // 1,026 bytes, though 516 scalars.
            ([Volatile(path: wide)], []),
            // A spread or a basis with a * its path lacks.
            ([Volatile(path: "/data/value", tolerance: Tolerance(spread: "/data/rows/*"))], []),
            ([Volatile(path: "/data/value", generated: true, basis: "/data/bases/*")], []),
            // The same declaration twice, once with the collection it defaults to, or with its kinds reordered.
            ([Volatile(path: "/data/x"), Volatile(collection: "entities", path: "/data/x")], []),
            ([Volatile(kinds: ["a", "b"], path: "/data/x"), Volatile(kinds: ["b", "a"], path: "/data/x")], []),
            ([], [Presentation(field: "display"), Presentation(collection: "entities", field: "display")]),
            // A presentation field a volatile path addresses, and a basis a volatile path overlaps.
            ([Volatile(path: "/data/custom")], [Presentation(field: "custom")]),
            ([Volatile(path: "/data/*")], [Presentation(field: "custom")]),
            (
                [
                    Volatile(path: "/data/summary", generated: true, basis: "/data/basis"),
                    Volatile(path: "/data/basis/model"),
                ],
                []
            ),
        ]
        var refused = declarations.map { volatile, presentation in
            var extraction = builtIn
            extraction.volatile = volatile.isEmpty ? nil : volatile
            extraction.presentation = presentation.isEmpty ? nil : presentation
            return extraction
        }
        // A generated value whose basis is null, missing or not a basis, and a basis without its value.
        let data: [JSONObject] = [
            ["summary": "An API", "basis": nil], ["summary": "An API"], ["summary": "An API", "basis": [:]],
            ["summary": "An API", "basis": ["1model": "m1"]], ["summary": "An API", "basis": ["model": ""]],
            ["basis": ["model": "m1"]],
        ]
        for each in data {
            var extraction = builtIn
            extraction.volatile = [Volatile(path: "/data/summary", generated: true, basis: "/data/basis")]
            extraction.entities.append(Entity(id: "acme:doc", kind: "doc", label: "Doc", data: each))
            refused.append(extraction)
        }
        return refused
    }
}
