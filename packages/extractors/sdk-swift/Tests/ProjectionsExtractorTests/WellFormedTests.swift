import Testing

@testable import ProjectionsExtractor
@testable import ProjectionsExtractorTesting

/// The extension harness's declaration and basis checks, each case naming the diagnostic the Engine gives first.
@Suite(.watched) struct WellFormedTests {
    /// A pointer of `bytes` UTF-8 bytes, every segment below `/data/` an escaped `/`.
    static func escaped(_ bytes: Int) -> String {
        "/data/" + String(repeating: "~1", count: (bytes - 6) / 2) + String(repeating: "x", count: (bytes - 6) % 2)
    }

    /// `volatile` and `presentation` declarations, and an entity of kind `doc` with `data`, if any.
    static func extraction(
        _ volatile: [Volatile] = [], _ presentation: [Presentation] = [], data: JSONObject? = nil
    ) -> Extraction {
        var extraction = Extraction()
        extraction.volatile = volatile.isEmpty ? nil : volatile
        extraction.presentation = presentation.isEmpty ? nil : presentation
        if let data {
            extraction.entities = [Entity(id: "acme:doc", kind: "doc", label: "Doc", data: data)]
        }
        return extraction
    }

    static let generated = Volatile(path: "/data/summary", generated: true, basis: "/data/basis")
    static let rows = Volatile(path: "/data/rows/*/summary", generated: true, basis: "/data/rows/*/basis")
    static let atZeroOne = Volatile(path: "/data/rows/01/summary", generated: true, basis: "/data/rows/01/basis")

    /// A generated summary with `basis` as its basis value.
    static func summarized(_ basis: JSONValue) -> Extraction {
        extraction([generated], data: ["summary": "An API", "basis": basis])
    }

    static func parts(_ count: Int) -> JSONValue {
        .object(JSONObject((0..<count).map { ("p\($0)", JSONValue.string("v")) }))
    }

    /// A basis whose one part's name is `bytes` long.
    static func named(_ bytes: Int) -> JSONValue {
        .object(JSONObject([("m" + String(repeating: "x", count: bytes - 1), "m1")]))
    }

    /// The first problem the harness reports in `extraction`, or nil when it accepts it.
    static func refusal(_ extraction: Extraction) -> String? {
        do {
            _ = try Preservation.compose(builtIn: { Extraction() }, extend: { extraction })
            return nil
        } catch {
            return (error as? PreservationError)?.message ?? "\(error)"
        }
    }

    static let refused: [(Extraction, String)] = [
        (extraction([Volatile(path: "/data/summary", generated: true)]), "/volatile/0 is a generated value exactly"),
        (extraction([Volatile(path: "/x")]), "/volatile/0/path must be a pointer"),
        (extraction([Volatile(path: "/data/a~2")]), "/volatile/0/path must be a pointer"),
        (extraction([Volatile(path: "/data/~*")]), "/volatile/0/path must be a pointer"),
        // 1,026 bytes, though 516 scalars; and one byte past the limit, every segment escaped.
        (extraction([Volatile(path: "/data/" + String(repeating: "\u{E9}", count: 510))]), "/volatile/0/path must"),
        (extraction([Volatile(path: escaped(1025))]), "/volatile/0/path must be a pointer"),
        (extraction([Volatile(path: "/data/a", tolerance: Tolerance(factor: 2))]), "/volatile/0/tolerance must have"),
        // A spread or a basis with a * its path lacks.
        (
            extraction([Volatile(path: "/data/value", tolerance: Tolerance(spread: "/data/rows/*"))]),
            "/volatile/0/tolerance/spread may only use the * segments"
        ),
        (
            extraction([Volatile(path: "/data/value", generated: true, basis: "/data/bases/*")]),
            "/volatile/0/basis may only use the * segments"
        ),
        // The same declaration twice: with the collection it defaults to, with its kinds reordered, and with kinds
        // that join with NUL, in UTF-16 order, to the same text, as the Engine keys them.
        (
            extraction([Volatile(path: "/data/x"), Volatile(collection: "entities", path: "/data/x")]),
            "/volatile/1 repeats"
        ),
        (
            extraction([Volatile(kinds: ["a", "b"], path: "/data/x"), Volatile(kinds: ["b", "a"], path: "/data/x")]),
            "/volatile/1 repeats"
        ),
        (
            extraction([Volatile(kinds: ["a", "b"], path: "/data/x"), Volatile(kinds: ["a\u{0}b"], path: "/data/x")]),
            "/volatile/1 repeats"
        ),
        (
            extraction([
                Volatile(kinds: ["\u{FFFF}", "\u{10000}"], path: "/data/x"),
                Volatile(kinds: ["\u{10000}\u{0}\u{FFFF}"], path: "/data/x"),
            ]),
            "/volatile/1 repeats"
        ),
        // A repeat comes before a later declaration's own problem, as the Engine reads them in turn.
        (
            extraction([Volatile(path: "/data/x"), Volatile(path: "/data/x"), Volatile(path: "/outside")]),
            "/volatile/1 repeats"
        ),
        (extraction([], [Presentation(field: "")]), "/presentation/0/field must be a nonblank"),
        (
            extraction([], [Presentation(field: "display"), Presentation(collection: "entities", field: "display")]),
            "/presentation/1 repeats"
        ),
        // A presentation field a volatile path, basis or spread addresses, and a basis a volatile path overlaps.
        (extraction([Volatile(path: "/data/custom")], [Presentation(field: "custom")]), "/presentation/0/field custom"),
        (extraction([Volatile(path: "/data/*")], [Presentation(field: "custom")]), "/presentation/0/field custom"),
        (
            extraction(
                [Volatile(path: "/data/s", generated: true, basis: "/data/custom/basis")],
                [Presentation(field: "custom")]),
            "/presentation/0/field custom"
        ),
        (
            extraction(
                [Volatile(path: "/data/v", tolerance: Tolerance(spread: "/data/custom"))],
                [Presentation(field: "custom")]),
            "/presentation/0/field custom"
        ),
        (extraction([generated, Volatile(path: "/data/basis/model")]), "/volatile/0/basis can't be volatile"),
        // A generated value whose basis is null, missing or not a basis, and a basis without its value.
        (summarized(.null), "/entities/0/data/basis must be an object of 1 to 16"),
        (extraction([generated], data: ["summary": "An API"]), "/entities/0/data/summary is a generated value without"),
        (summarized([:]), "/entities/0/data/basis must be an object of 1 to 16"),
        (summarized(parts(17)), "/entities/0/data/basis must be an object of 1 to 16"),
        (summarized(["1model": "m1"]), "/entities/0/data/basis/1model must be a letter"),
        (summarized(named(65)), "must be a letter"),
        (summarized(["model": ""]), "/entities/0/data/basis/model must be a nonempty string"),
        (summarized(["model": .string(String(repeating: "x", count: 257))]), "/data/basis/model must be a nonempty"),
        (extraction([generated], data: ["basis": ["model": "m1"]]), "/entities/0/data/basis is a basis without"),
        (
            extraction(
                [rows], data: ["rows": [["summary": "a", "basis": ["model": "m1"]], ["basis": ["model": "m1"]]]]),
            "/entities/0/data/rows/1/basis is a basis without"
        ),
        // `01` names an object's key, though never an array's index.
        (
            extraction([atZeroOne], data: ["rows": ["01": ["summary": "a"]]]),
            "/entities/0/data/rows/01/summary is a generated value without"
        ),
    ]

    /// An extraction that names `paths` as missing.
    static func missing(_ paths: [String]) -> Extraction {
        var extraction = Extraction()
        extraction.missingInputs = paths
        return extraction
    }

    static let refusedInputs: [Extraction] = [
        missing((0...256).map { "file\($0)" }),
        missing([String(repeating: "\u{E9}", count: 1025)]),
        missing(["a\u{0}b"]),
        missing(["a", "a"]),
    ]

    static let accepted: [Extraction] = [
        missing((0..<256).map { "file\($0)" }),
        // 1,024 scalars, though 2,048 bytes.
        missing([String(repeating: "\u{E9}", count: 1024)]),
        extraction([Volatile(path: "/data/~0rows/*", tolerance: Tolerance(spread: "/data/sd", factor: 2))]),
        extraction([], [Presentation(kinds: ["service"], field: "display")]),
        extraction([Volatile(path: escaped(1024))]),
        // `~0*` is the key `~*`, not a wildcard, so a spread may use it.
        extraction([Volatile(path: "/data/~0*", tolerance: Tolerance(spread: "/data/~0*"))]),
        extraction([Volatile(kinds: ["a", "b"], path: "/data/x"), Volatile(kinds: ["a"], path: "/data/x")]),
        summarized(["model": "m1", "input": "api.md"]),
        summarized(parts(16)),
        summarized(named(64)),
        summarized(["model": " "]),
        summarized(["model": .string(String(repeating: "x", count: 256))]),
        extraction([rows], data: ["rows": [["summary": "a", "basis": ["model": "m1"]], ["title": "b"]]]),
        extraction([atZeroOne], data: ["rows": [["summary": "a"], ["summary": "b"]]]),
    ]

    @Test func refusesWhatTheEngineRefusesWithItsFirstDiagnostic() {
        for (extraction, expected) in Self.refused {
            let refusal = Self.refusal(extraction)
            #expect(refusal?.contains(expected) == true, "\(expected): \(refusal ?? "accepted")")
        }
    }

    @Test func refusesMissingInputsTheEngineRefuses() {
        for extraction in Self.refusedInputs {
            let refusal = Self.refusal(extraction)
            #expect(refusal?.contains("/missingInputs must be at most 256") == true, "\(refusal ?? "accepted")")
        }
    }

    @Test func acceptsWhatTheEngineAccepts() {
        for extraction in Self.accepted {
            #expect(Self.refusal(extraction) == nil, "\(extraction)")
        }
    }
}
