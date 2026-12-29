import ProjectionsExtractor

// What the Engine checks across an extraction's declarations once each is well formed on its own
// (WellFormedDeclarations.swift), as ``WellFormed`` checks it.
extension WellFormed {
    /// A volatile or presentation declaration as the Engine normalizes it: its collection (`entities` unless it names
    /// one), its kinds (nil for every kind) sorted by UTF-16 code units, and a volatile one's pointers, parsed once.
    struct Declared {
        let collection: String
        let kinds: [String]?
        let object: JSONObject
        let path: [Segment]
        let basis: [Segment]?
        let spread: [Segment]?

        init(_ object: JSONObject, path: [Segment] = [], basis: [Segment]? = nil, spread: [Segment]? = nil) {
            self.object = object
            collection = object.string("collection") ?? "entities"
            kinds = object.array("kinds")?.compactMap(\.stringValue).sorted {
                $0.utf16.lexicographicallyPrecedes($1.utf16)
            }
            self.path = path
            self.basis = basis
            self.spread = spread
        }

        /// What makes two volatile declarations the same, as the Engine keys them: their collection, path, and kinds
        /// joined with NUL, so `["a", "b"]` and `["a\u{0}b"]` are the same kinds there.
        var volatileKey: [[UInt8]] {
            // Follows the Engine's key; https://github.com/githubnext/projections/issues/2017 changes it to the kinds list.
            let joined = (kinds ?? []).joined(separator: "\u{0}")
            return [Array(collection.utf8), Array((object.string("path") ?? "").utf8), Array(joined.utf8)]
                + [[kinds == nil ? 0 : 1]]
        }

        /// What makes two presentation declarations the same, as the Engine keys them: their collection, field and
        /// kinds.
        var presentationKey: [[UInt8]] {
            [Array(collection.utf8), Array((object.string("field") ?? "").utf8), [kinds == nil ? 0 : 1]]
                + (kinds ?? []).map { Array($0.utf8) }
        }

        /// A volatile declaration's place in the Engine's canonical order: by collection, path, then kinds (every kind
        /// first), each by UTF-16 code units.
        var order: [[UInt16]] {
            [Array(collection.utf16), Array((object.string("path") ?? "").utf16), [kinds == nil ? 0 : 1]]
                + (kinds ?? []).map { Array($0.utf16) }
        }

        /// Whether the two apply to one item: the same collection, and a kind in common (none is every kind).
        func shares(_ other: Declared) -> Bool {
            guard collection.utf8.elementsEqual(other.collection.utf8) else { return false }
            guard let kinds, let others = other.kinds else { return true }
            return kinds.contains { kind in others.contains { $0.utf8.elementsEqual(kind.utf8) } }
        }
    }

    /// Fails when a volatile path overlaps a basis, which never varies.
    static func unvariedBases(_ volatile: [Declared]) throws {
        for (index, declaration) in volatile.enumerated() {
            guard let basis = declaration.basis else { continue }
            if volatile.contains(where: { declaration.shares($0) && overlap(basis, $0.path) }) {
                throw malformed("/volatile/\(index)/basis can't be volatile, and a volatile path overlaps it")
            }
        }
    }

    /// Fails when a volatile pointer that applies to `presentation`'s items addresses its field.
    static func unaddressed(_ presentation: Declared, by volatile: [Declared], _ at: String) throws {
        let field = presentation.object.string("field") ?? ""
        for other in volatile where presentation.shares(other) {
            let addressed = [other.path, other.basis, other.spread].compactMap { $0?.first }.contains { first in
                first == .any || first == .key(field)
            }
            if addressed {
                throw malformed("\(at)/field \(field) can't be presentation: a volatile pointer addresses it")
            }
        }
    }
}
