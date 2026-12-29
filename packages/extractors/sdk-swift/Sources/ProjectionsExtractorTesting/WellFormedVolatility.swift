import ProjectionsExtractor

// What the Engine checks across an extraction's declarations, and against its items' data, once each declaration is
// well formed on its own (WellFormedDeclarations.swift), as ``WellFormed`` checks it.
extension WellFormed {
    /// A volatile or presentation declaration as the Engine normalizes it: its collection (`entities` unless it names
    /// one) and its kinds (nil for every kind).
    struct Declared {
        let collection: String
        let kinds: [String]?
        let object: JSONObject

        init(_ object: JSONObject) {
            self.object = object
            collection = object.string("collection") ?? "entities"
            kinds = object.array("kinds")?.compactMap(\.stringValue)
        }

        /// What tells two declarations of one kind apart besides `field`, in bytes: one with the same key repeats it.
        func key(_ field: String) -> [[UInt8]] {
            let sorted = (kinds ?? []).map { Array($0.utf8) }.sorted { $0.lexicographicallyPrecedes($1) }
            return [Array(collection.utf8), Array(field.utf8), [kinds == nil ? 0 : 1]] + sorted
        }

        /// Whether the two apply to one item: the same collection, and a kind in common (none is every kind).
        func shares(_ other: Declared) -> Bool {
            guard collection.utf8.elementsEqual(other.collection.utf8) else { return false }
            guard let kinds, let others = other.kinds else { return true }
            return kinds.contains { kind in others.contains { $0.utf8.elementsEqual(kind.utf8) } }
        }

        var path: [Segment] { segments(object["path"]) ?? [] }
        var basis: [Segment]? { segments(object["basis"]) }
        var spread: [Segment]? { object.object("tolerance").flatMap { segments($0["spread"]) } }
    }

    static func volatility(_ document: JSONObject) throws {
        let volatile = (document.array("volatile") ?? []).compactMap(\.objectValue).map(Declared.init)
        let presentation = (document.array("presentation") ?? []).compactMap(\.objectValue).map(Declared.init)
        try unrepeated(volatile, "/volatile") { $0.object.string("path") ?? "" }
        try unrepeated(presentation, "/presentation") { $0.object.string("field") ?? "" }
        for (index, declaration) in volatile.enumerated() {
            guard let basis = declaration.basis else { continue }
            if volatile.contains(where: { declaration.shares($0) && overlap(basis, $0.path) }) {
                throw malformed("/volatile/\(index)/basis can't be volatile, and a volatile path overlaps it")
            }
        }
        for (index, declaration) in presentation.enumerated() {
            let field = declaration.object.string("field") ?? ""
            for other in volatile where declaration.shares(other) {
                let addressed = [other.path, other.basis, other.spread].compactMap { $0?.first }.contains { first in
                    first == .any || first == .key(field)
                }
                if addressed {
                    throw malformed(
                        "/presentation/\(index)/field \(field) can't be presentation: a volatile pointer addresses it")
                }
            }
        }
        try bases(document, volatile)
    }

    private static func unrepeated(_ declarations: [Declared], _ at: String, _ field: (Declared) -> String) throws {
        var seen = Set<[[UInt8]]>()
        for (index, declaration) in declarations.enumerated()
        where !seen.insert(declaration.key(field(declaration))).inserted {
            throw malformed(
                "\(at)/\(index) repeats another declaration's collection, kinds and \(at == "/volatile" ? "path" : "field")"
            )
        }
    }
}
