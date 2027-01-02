import ProjectionsExtractor

/// Leaving symbols out of the graphs: ``SwiftAPI/retainSymbols(_:_:)``.
enum Retained {
    /// The relationships whose source can't be part of the API without their target: a member and its type, an
    /// extension and the type it extends, a requirement and its protocol, a default implementation and the requirement
    /// it implements.
    private static let dependent = [
        "memberOf", "extensionTo", "requirementOf", "optionalRequirementOf", "defaultImplementationOf",
    ]

    /// A symbol's or a relationship end's precise identifier.
    private static func usr(_ value: JSONValue) -> String? {
        value.stringValue ?? value["identifier"]["precise"].stringValue
    }

    static func retain(_ graphs: inout [JSONValue], _ keep: (JSONValue) throws -> Bool) rethrows {
        var removed = Set<Bytes>()
        for symbol in graphs.flatMap({ $0["symbols"].items }) where try !keep(symbol) {
            if let usr = usr(symbol) {
                removed.insert(Bytes(usr))
            }
        }
        while true {
            let dependents = graphs.flatMap { $0["relationships"].items }
                .filter { relationship in
                    relationship["kind"].stringValue.map { dependent.containsBytes($0) } ?? false
                }
                .filter { relationship in usr(relationship["target"]).map { removed.contains(Bytes($0)) } ?? false }
                .compactMap { usr($0["source"]) }
                .map(Bytes.init)
                .filter { !removed.contains($0) }
            if dependents.isEmpty {
                break
            }
            removed.formUnion(dependents)
        }
        for index in graphs.indices {
            var graph = graphs[index]
            if let symbols = graph["symbols"].arrayValue {
                graph = graph.setting(
                    "symbols",
                    .array(symbols.filter { symbol in usr(symbol).map { !removed.contains(Bytes($0)) } ?? true }))
            }
            if let relationships = graph["relationships"].arrayValue {
                graph = graph.setting(
                    "relationships",
                    .array(
                        relationships.filter { relationship in
                            ["source", "target"].allSatisfy { end in
                                usr(relationship[end]).map { !removed.contains(Bytes($0)) } ?? true
                            }
                        }))
            }
            graphs[index] = graph
        }
    }
}
