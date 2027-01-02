import ProjectionsExtractor

/// The manifest `swift package dump-package` prints: SwiftPM's own evaluation of `Package.swift`. The built-in reads its
/// library products' targets, and checks the rest is what it reads, as the Swift built-ins read it.
enum Manifest {
    /// The failure of `swift package dump-package` output the Swift built-ins don't read: a Swift version whose output
    /// differs.
    static let unread =
        "swift package dump-package wrote a manifest this extractor doesn't read: try another Swift version, or report it at https://github.com/githubnext/projections/issues"

    /// The targets of the library products of the manifest `document` describes.
    static func libraryTargets(_ document: JSONValue) throws -> Set<Bytes> {
        try object(document, "dump-package output")
        var targets = Set<Bytes>()
        for product in try array(document["products"], "products") {
            _ = try Options.text(product["name"], "product.name")
            let (kind, detail) = try variant(product["type"], "product.type")
            if Bytes.same(kind, "library") {
                _ = try Options.text(
                    try first(try array(detail, "library linkage"), "library linkage"), "library linkage")
            }
            let named = try Options.strings(product["targets"], "product.targets")
            if Bytes.same(kind, "library") {
                targets.formUnion(named.map(Bytes.init))
            }
        }
        for dependency in try array(document["dependencies"], "dependencies") {
            try self.dependency(dependency)
        }
        for target in try array(document["targets"], "targets") {
            try self.target(target)
        }
        _ = try Options.text(document["name"], "name")
        return targets
    }

    private static func object(_ value: JSONValue, _ label: String) throws {
        guard value.objectValue != nil else { throw InputError("\(label) must be an object") }
    }

    private static func array(_ value: JSONValue, _ label: String) throws -> [JSONValue] {
        guard let items = value.arrayValue else { throw InputError("\(label) must be an array") }
        return items
    }

    /// The first of `items`, which must have one.
    private static func first(_ items: [JSONValue], _ label: String) throws -> JSONValue {
        guard let first = items.first else { throw InputError("\(label) must not be empty") }
        return first
    }

    /// The single member of an enum-like object (`{"library": ["automatic"]}`): its name and value.
    private static func variant(_ value: JSONValue, _ label: String) throws -> (String, JSONValue) {
        guard let object = value.objectValue else { throw InputError("\(label) must be an object") }
        guard object.count == 1, let name = object.keys.first else {
            throw InputError("\(label) isn't a single-case value")
        }
        return (name, object[name]!)
    }

    private static func dependency(_ value: JSONValue) throws {
        let (kind, described) = try variant(value, "dependency")
        guard let detail = try array(described, "dependency").first else { throw InputError("empty dependency") }
        _ = try Options.text(detail["identity"], "dependency.identity")
        switch kind {
        case _ where Bytes.same(kind, "sourceControl"):
            let (place, located) = try variant(detail["location"], "dependency.location")
            let location = try first(try array(located, "dependency.location"), "dependency.location")
            _ = try Options.text(
                Bytes.same(place, "remote") ? location["urlString"] : location, "dependency.location")
            try requirement(detail["requirement"])
        case _ where Bytes.same(kind, "fileSystem"):
            _ = try Options.text(detail["path"], "dependency.path")
        case _ where Bytes.same(kind, "registry"):
            try requirement(detail["requirement"])
        default:
            throw InputError("Unknown dependency kind `\(kind)`")
        }
    }

    private static func requirement(_ value: JSONValue) throws {
        let (kind, described) = try variant(value, "requirement")
        guard let first = try array(described, "requirement").first else { throw InputError("empty requirement") }
        if Bytes.same(kind, "range") {
            _ = try Options.text(first["lowerBound"], "lowerBound")
            _ = try Options.text(first["upperBound"], "upperBound")
        } else if Bytes.same(kind, "exact") || Bytes.same(kind, "branch") || Bytes.same(kind, "revision") {
            _ = try Options.text(first, kind)
        } else {
            throw InputError("Unknown requirement kind `\(kind)`")
        }
    }

    private static func target(_ value: JSONValue) throws {
        _ = try Options.text(value["name"], "target.name")
        _ = try Options.text(value["type"], "target.type")
        for dependency in try array(value["dependencies"], "target.dependencies") {
            let (kind, described) = try variant(dependency, "target dependency")
            let detail = try array(described, "target dependency")
            _ = try Options.text(try element(detail, 0), "target dependency name")
            let condition: JSONValue
            if Bytes.same(kind, "byName") || Bytes.same(kind, "target") {
                condition = try element(detail, 1)
            } else if Bytes.same(kind, "product") {
                condition = try element(detail, 3)
            } else {
                throw InputError("Unknown target dependency kind `\(kind)`")
            }
            if !condition.isNull {
                for key in ["platformNames", "traits"] where !condition[key].isNull {
                    _ = try Options.strings(condition[key], key)
                }
            }
        }
    }

    /// The item at `index` of a target dependency, which must have it.
    private static func element(_ items: [JSONValue], _ index: Int) throws -> JSONValue {
        guard index < items.count else { throw InputError("A target dependency must have \(index + 1) fields") }
        return items[index]
    }
}
