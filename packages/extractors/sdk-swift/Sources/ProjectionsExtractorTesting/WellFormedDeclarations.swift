import ProjectionsExtractor

// The extraction's volatile and presentation declarations, closed, as the extraction schema defines them and
// ``WellFormed`` checks them.
extension WellFormed {
    /// The most declarations of each kind an extraction holds.
    static let maxDeclarations = 256

    /// The longest pointer, in characters.
    static let maxPointerLength = 1024

    static func declarations(_ document: JSONObject) throws {
        if let volatile = document["volatile"] {
            try list(volatile, "/volatile", volatileDeclaration)
        }
        if let presentation = document["presentation"] {
            try list(presentation, "/presentation", presentationDeclaration)
        }
    }

    private static func list(_ value: JSONValue, _ at: String, _ check: (JSONObject, String) throws -> Void) throws {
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

    private static func volatileDeclaration(_ declaration: JSONObject, _ at: String) throws {
        try scoped(declaration, at, ["collection", "kinds", "path", "tolerance", "generated", "basis"])
        let generated = declaration["generated"]
        if !pointer(declaration["path"]) {
            throw malformed("\(at)/path must be a pointer under /data/")
        } else if let generated, generated != .bool(true) {
            throw malformed("\(at)/generated must be true")
        } else if (generated == nil) != (declaration["basis"] == nil) {
            throw malformed("\(at) is a generated value exactly when it has a basis")
        } else if let basis = declaration["basis"], !pointer(basis) {
            throw malformed("\(at)/basis must be a pointer under /data/")
        } else if generated != nil, declaration["tolerance"] != nil {
            throw malformed("\(at) is a generated value, which has no tolerance")
        }
        if let tolerance = declaration["tolerance"] {
            try self.tolerance(tolerance, "\(at)/tolerance")
        }
    }

    private static func tolerance(_ value: JSONValue, _ at: String) throws {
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
        } else if let spread = tolerance["spread"], !pointer(spread) {
            throw malformed("\(at)/spread must be a pointer under /data/")
        } else if tolerance["factor"] != nil, tolerance["spread"] == nil {
            throw malformed("\(at)/factor needs a spread")
        }
    }

    private static func presentationDeclaration(_ declaration: JSONObject, _ at: String) throws {
        try scoped(declaration, at, ["collection", "kinds", "field"])
        guard text(declaration["field"]) else { throw malformed("\(at)/field must be a nonblank data key") }
    }

    /// Whether `value` is a JSON pointer under `/data/`, its `~` escapes as RFC 6901 writes them.
    private static func pointer(_ value: JSONValue?) -> Bool {
        guard let pointer = value?.stringValue, pointer.unicodeScalars.count <= maxPointerLength,
            pointer.utf8.starts(with: "/data/".utf8)
        else {
            return false
        }
        let scalars = Array(pointer.unicodeScalars)
        return scalars.indices.allSatisfy { index in
            scalars[index] != "~" || (index + 1 < scalars.count && ["0", "1"].contains(scalars[index + 1]))
        }
    }
}
