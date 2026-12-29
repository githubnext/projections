import ProjectionsExtractor

// The extraction's volatile and presentation declarations, closed, as the extraction schema defines them and
// ``WellFormed`` checks them.
extension WellFormed {
    /// The most declarations of each kind an extraction holds.
    static let maxDeclarations = 256

    /// Checks the declarations in the Engine's order: each volatile one on its own and against those before it, their
    /// bases against their paths, then each presentation one the same way.
    ///
    /// - Returns: The volatile declarations, parsed once, in the Engine's canonical order.
    static func declarations(_ document: JSONObject) throws -> [Declared] {
        var volatile: [Declared] = []
        var seen = Set<[[UInt8]]>()
        try list(document["volatile"], "/volatile") { object, at in
            let declaration = try volatileDeclaration(object, at)
            guard seen.insert(declaration.volatileKey).inserted else {
                throw malformed("\(at) repeats another declaration's collection, kinds and path")
            }
            volatile.append(declaration)
        }
        try unvariedBases(volatile)
        volatile.sort { $0.order.lexicographicallyPrecedes($1.order) { $0.lexicographicallyPrecedes($1) } }
        seen = []
        try list(document["presentation"], "/presentation") { object, at in
            try scoped(object, at, ["collection", "kinds", "field"])
            guard text(object["field"]) else { throw malformed("\(at)/field must be a nonblank data key") }
            let declaration = Declared(object)
            guard seen.insert(declaration.presentationKey).inserted else {
                throw malformed("\(at) repeats another declaration's collection, kinds and field")
            }
            try unaddressed(declaration, by: volatile, at)
        }
        return volatile
    }

    private static func list(_ value: JSONValue?, _ at: String, _ check: (JSONObject, String) throws -> Void) throws {
        guard let value else { return }
        guard let declarations = value.arrayValue, declarations.count <= maxDeclarations else {
            throw malformed("\(at) must be an array of at most \(maxDeclarations) declarations")
        }
        for (index, declaration) in declarations.enumerated() {
            guard let object = declaration.objectValue else { throw malformed("\(at)/\(index) must be an object") }
            try check(object, "\(at)/\(index)")
        }
    }

    /// The fields a declaration of either kind has: only `allowed`, a `collection` of items and `kinds` of them.
    private static func scoped(_ declaration: JSONObject, _ at: String, _ allowed: Set<String>) throws {
        if let unknown = declaration.keys.filter({ !allowed.contains($0) }).min() {
            throw malformed("\(at) has no field \(unknown)")
        } else if let collection = declaration["collection"], collection != "entities", collection != "relationships" {
            throw malformed("\(at)/collection must be entities or relationships")
        } else if let kinds = declaration["kinds"], !uniqueTexts(kinds) || kinds.arrayValue?.isEmpty != false {
            throw malformed("\(at)/kinds must be distinct nonblank kinds, at least one")
        }
    }

    private static func volatileDeclaration(_ declaration: JSONObject, _ at: String) throws -> Declared {
        try scoped(declaration, at, ["collection", "kinds", "path", "tolerance", "generated", "basis"])
        let generated = declaration["generated"]
        guard let path = segments(declaration["path"]) else {
            throw malformed("\(at)/path must be a pointer under /data/ of at most \(maxPointerBytes) bytes")
        }
        var basis: [Segment]?
        var spread: [Segment]?
        if let generated, generated != .bool(true) {
            throw malformed("\(at)/generated must be true")
        } else if (generated == nil) != (declaration["basis"] == nil) {
            throw malformed("\(at) is a generated value exactly when it has a basis")
        } else if let value = declaration["basis"] {
            basis = try dependent(value, on: path, "\(at)/basis")
        }
        if generated != nil, declaration["tolerance"] != nil {
            throw malformed("\(at) is a generated value, which has no tolerance")
        } else if let tolerance = declaration["tolerance"] {
            spread = try self.tolerance(tolerance, path, "\(at)/tolerance")
        }
        return Declared(declaration, path: path, basis: basis, spread: spread)
    }

    /// A basis or spread: a pointer under `/data/` that uses only the `*` segments its declaration's `path` has.
    private static func dependent(_ value: JSONValue, on path: [Segment], _ at: String) throws -> [Segment] {
        guard let inner = segments(value) else {
            throw malformed("\(at) must be a pointer under /data/ of at most \(maxPointerBytes) bytes")
        }
        guard wildcards(inner) <= wildcards(path) else {
            throw malformed("\(at) may only use the * segments its path has")
        }
        return inner
    }

    /// - Returns: The tolerance's spread, if it has one.
    private static func tolerance(_ value: JSONValue, _ path: [Segment], _ at: String) throws -> [Segment]? {
        let bound = { (value: JSONValue?) in
            value.map { $0.numberValue.map { $0.doubleValue.isFinite && $0.doubleValue >= 0 } ?? false } ?? true
        }
        guard let tolerance = value.objectValue,
            Set(tolerance.keys).isSubset(of: ["absolute", "relative", "spread", "factor"]),
            ["absolute", "relative", "spread"].contains(where: { tolerance[$0] != nil })
        else {
            throw malformed("\(at) must have an absolute, relative or spread bound, and nothing else but a factor")
        }
        if !bound(tolerance["absolute"]) || !bound(tolerance["relative"]) || !bound(tolerance["factor"]) {
            throw malformed("\(at)'s bounds must be numbers from 0")
        } else if tolerance["factor"] != nil, tolerance["spread"] == nil {
            throw malformed("\(at)/factor needs a spread")
        } else if let spread = tolerance["spread"] {
            return try dependent(spread, on: path, "\(at)/spread")
        } else {
            return nil
        }
    }
}
