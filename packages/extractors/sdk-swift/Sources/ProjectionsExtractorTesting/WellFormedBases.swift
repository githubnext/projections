import ProjectionsExtractor

// Each generated value's basis in its item's data, as the Engine checks it (its volatility/basis.rs) and
// ``WellFormed`` checks it: an item has a valid basis exactly where it has the generated value.
extension WellFormed {
    /// The most parts a basis holds.
    static let maxBasisParts = 16

    /// The most UTF-8 bytes a basis part's value holds.
    static let maxBasisPartBytes = 256

    /// The longest basis part name, in bytes: a letter, then up to 63 more.
    static let maxBasisNameBytes = 64

    /// A value a pointer reaches: an item's `data`, or a value inside it.
    private enum Node {
        case data(JSONObject)
        case value(JSONValue)

        var keys: [String] {
            switch self {
            case .data(let object), .value(.object(let object)): object.keys
            case .value(.array(let items)): items.indices.map(String.init)
            default: []
            }
        }

        func child(_ key: String) -> Node? {
            switch self {
            case .data(let object), .value(.object(let object)): return object[key].map(Node.value)
            case .value(.array(let items)):
                // An index as JSON writes one: no sign and no leading zero.
                guard
                    key == "0" || (key.first != "0" && !key.isEmpty && key.utf8.allSatisfy { (48...57).contains($0) }),
                    let index = Int(key), items.indices.contains(index)
                else {
                    return nil
                }
                return .value(items[index])
            default: return nil
            }
        }
    }

    /// A concrete path a declared one reaches in `data`: its keys, and the keys its `*` segments took, in order.
    private typealias Reached = (keys: [String], bound: [String])

    /// Checks each generated value of `volatile`, declarations in the Engine's canonical order and items in theirs, with
    /// each declaration's pointers parsed once.
    static func bases(_ document: JSONObject, _ volatile: [Declared]) throws {
        for declaration in volatile {
            guard let basis = declaration.basis else { continue }
            for (index, value) in (document.array(declaration.collection) ?? []).enumerated() {
                guard let item = value.objectValue, applies(declaration, item) else { continue }
                let data = item.object("data") ?? JSONObject()
                try check(data, declaration.path, basis, "/\(declaration.collection)/\(index)")
            }
        }
    }

    private static func applies(_ declaration: Declared, _ item: JSONObject) -> Bool {
        guard let kinds = declaration.kinds else { return true }
        let kind = item.string("kind") ?? ""
        return kinds.contains { $0.utf8.elementsEqual(kind.utf8) }
    }

    private static func check(_ data: JSONObject, _ path: [Segment], _ basis: [Segment], _ at: String) throws {
        let values = expand(path, data)
        for value in values {
            let keys = render(basis, value.bound)
            guard let found = lookup(keys, data) else {
                throw malformed(
                    "\(at)\(rendered(value.keys)) is a generated value without its basis at \(rendered(keys))")
            }
            try basisValue(found, "\(at)\(rendered(keys))")
        }
        for reached in expand(basis, data) where !values.contains(where: { exact($0.bound, prefix: reached.bound) }) {
            throw malformed("\(at)\(rendered(reached.keys)) is a basis without its generated value")
        }
    }

    private static func basisValue(_ value: JSONValue, _ at: String) throws {
        guard let parts = value.objectValue, (1...maxBasisParts).contains(parts.count) else {
            throw malformed("\(at) must be an object of 1 to \(maxBasisParts) named parts")
        }
        for name in parts.keys {
            let scalars = Array(name.unicodeScalars)
            let named =
                scalars.first.map { $0.isASCII && $0.properties.isAlphabetic } == true
                && name.utf8.count <= maxBasisNameBytes
                && scalars.dropFirst().allSatisfy {
                    $0.isASCII && ($0.properties.isAlphabetic || ("0"..."9").contains($0) || $0 == "_" || $0 == "-")
                }
            guard named else {
                throw malformed("\(at)/\(name) must be a letter, then up to 63 letters, digits, _ or -")
            }
            guard let text = parts.string(name), !text.isEmpty, text.utf8.count <= maxBasisPartBytes else {
                throw malformed("\(at)/\(name) must be a nonempty string of at most \(maxBasisPartBytes) bytes")
            }
        }
    }

    /// Every concrete path `segments` reaches in `data`.
    private static func expand(_ segments: [Segment], _ data: JSONObject) -> [Reached] {
        var reached: [Reached] = []
        var pending: [(node: Node, rest: ArraySlice<Segment>, keys: [String], bound: [String])] = [
            (.data(data), segments[...], [], [])
        ]
        while let (node, rest, keys, bound) = pending.popLast() {
            guard let segment = rest.first else {
                reached.append((keys, bound))
                continue
            }
            let taken: [(String, Bool)] =
                if case .key(let key) = segment { [(key, false)] } else { node.keys.map { ($0, true) } }
            for (key, wild) in taken.reversed() {
                guard let child = node.child(key) else { continue }
                pending.append((child, rest.dropFirst(), keys + [key], wild ? bound + [key] : bound))
            }
        }
        return reached
    }

    /// `segments` with their `*` segments taking `bound`'s keys, in order.
    private static func render(_ segments: [Segment], _ bound: [String]) -> [String] {
        var wild = bound.makeIterator()
        return segments.map { segment in
            if case .key(let key) = segment { key } else { wild.next() ?? "" }
        }
    }

    private static func lookup(_ keys: [String], _ data: JSONObject) -> JSONValue? {
        var node = Node.data(data)
        for key in keys {
            guard let child = node.child(key) else { return nil }
            node = child
        }
        if case .value(let value) = node { return value } else { return nil }
    }

    private static func exact(_ keys: [String], prefix: [String]) -> Bool {
        keys.count >= prefix.count && zip(keys, prefix).allSatisfy { $0.utf8.elementsEqual($1.utf8) }
    }

    private static func rendered(_ keys: [String]) -> String {
        "/data"
            + keys.map { "/" + $0.replacingOccurrences(of: "~", with: "~0").replacingOccurrences(of: "/", with: "~1") }
            .joined()
    }
}
