import ProjectionsExtractor

/// Re-exported modules from outside the package. A module's symbol graph holds every declaration of the modules it
/// re-exports (`@_exported import`), under its own name: on Linux, `@_exported import FoundationNetworking` makes
/// `URLSession` one of the module's own symbols. The package's own declarations are those its modules declare, which a
/// symbol's precise identifier (USR) names (``SwiftAPI/declaringModule(_:)``), and, where the identifier doesn't say,
/// those the compiler located in the project's files or that are members of the package's own; a module of the package
/// that another re-exports stays folded in, as its clients see it. Everything else is left out of the graphs, and each
/// module from outside the package that a module re-exports is a single `re-export` declaration, as other languages'
/// re-exports of another package are.
enum Reexports {
    /// The relationships whose source is a member of their target.
    private static let membership = ["memberOf", "requirementOf", "optionalRequirementOf"]

    /// ``SwiftAPI/leaveOutReexported(_:package:located:)``.
    static func leaveOut(_ graphs: inout [JSONValue], package: Set<Bytes>, located: (String) -> Bool) -> [Bytes: Set<
        Bytes
    >] {
        var reexported: [Bytes: Set<Bytes>] = [:]
        for index in graphs.indices {
            let module = Bytes(graphs[index]["module"]["name"].stringValue ?? "")
            let modules = separate(&graphs[index], package, located)
            if !modules.isEmpty {
                reexported[module, default: []].formUnion(modules)
            }
        }
        return reexported
    }

    /// The precise identifiers of a graph's symbols that are the package's.
    private static func owned(_ graph: JSONValue, _ package: Set<Bytes>, _ located: (String) -> Bool) -> Set<Bytes> {
        var owned = Set<Bytes>()
        // Those whose identifiers name a module outside the package: never the package's, whatever they are members of.
        var outside = Set<Bytes>()
        for symbol in graph["symbols"].items {
            guard let usr = symbol["identifier"]["precise"].stringValue else { continue }
            if let module = SwiftAPI.declaringModule(symbol) {
                if package.contains(Bytes(module)) {
                    owned.insert(Bytes(usr))
                } else {
                    outside.insert(Bytes(usr))
                }
            } else if let uri = symbol["location"]["uri"].stringValue, located(uri) {
                owned.insert(Bytes(usr))
            }
        }
        let memberships: [(member: Bytes, parent: Bytes)] = graph["relationships"].items.compactMap { relationship in
            guard let kind = relationship["kind"].stringValue, membership.containsBytes(kind),
                let source = relationship["source"].stringValue, let target = relationship["target"].stringValue
            else { return nil }
            return (Bytes(source), Bytes(target))
        }
        while true {
            let members = memberships.filter {
                owned.contains($0.parent) && !owned.contains($0.member) && !outside.contains($0.member)
            }
            if members.isEmpty {
                return owned
            }
            owned.formUnion(members.map(\.member))
        }
    }

    /// ``leaveOut(_:package:located:)`` for one graph: the modules from outside the package it re-exports.
    private static func separate(_ graph: inout JSONValue, _ package: Set<Bytes>, _ located: (String) -> Bool) -> Set<
        Bytes
    > {
        let own = owned(graph, package, located)
        let symbols = graph["symbols"].items
        let isOwn = { (symbol: JSONValue) in
            symbol["identifier"]["precise"].stringValue.map { own.contains(Bytes($0)) } ?? false
        }
        let kept = symbols.filter(isOwn)
        let left = symbols.filter { !isOwn($0) }
        if left.isEmpty {
            return []
        }
        var foreign: [Bytes: JSONValue] = [:]
        for symbol in left {
            if let usr = symbol["identifier"]["precise"].stringValue {
                foreign[Bytes(usr)] = symbol
            }
        }
        let modules = Set(
            foreign.values.compactMap(SwiftAPI.declaringModule).map(Bytes.init).filter { !package.contains($0) })
        var extending: [Bytes: String] = [:]
        for symbol in kept {
            if let usr = symbol["identifier"]["precise"].stringValue,
                let module = symbol["swiftExtension"]["extendedModule"].stringValue
            {
                extending[Bytes(usr)] = module
            }
        }
        func inPackage(_ usr: String) -> Bool {
            own.contains(Bytes(usr))
                || Mangled.declaredIn(usr, constrained: false).map { package.contains(Bytes($0)) } ?? false
        }
        var blocks = Blocks()
        // The blocks the package's members make first, so a conformance finds its type's block, the module it is in
        // included, whatever order the relationships come in.
        for relationship in graph["relationships"].items where relationship["kind"].isString("memberOf") {
            if let source = relationship["source"].stringValue, let target = relationship["target"].stringValue,
                foreign[Bytes(source)] == nil, let extended = foreign[Bytes(target)]
            {
                _ = blocks.of(extended, module: extending[Bytes(source)])
            }
        }
        var relationships: [JSONValue] = []
        for relationship in graph["relationships"].items {
            guard let source = relationship["source"].stringValue, let target = relationship["target"].stringValue
            else { continue }
            let kind = relationship["kind"].stringValue ?? ""
            switch (foreign[Bytes(source)], foreign[Bytes(target)]) {
            case (let extended?, nil) where Bytes.same(kind, "conformsTo") && inPackage(target):
                // A conformance the package adds to a type left out: its extension block's.
                guard let block = blocks.of(extended, module: nil) else { continue }
                relationships.append(relationship.setting("source", .string(block)))
            case (.some, _):
                break
            case (nil, let extended?) where Bytes.same(kind, "memberOf"):
                // A member the package adds to a type left out: a member of its extension block.
                guard let block = blocks.of(extended, module: extending[Bytes(source)]) else { continue }
                relationships.append(relationship.setting("target", .string(block)))
            case (nil, .some) where Bytes.same(kind, "defaultImplementationOf"):
                // Its requirement left out, a default implementation is the package's declaration.
                break
            case (nil, let extended?):
                var kept = relationship
                if relationship.objectValue?.contains("targetFallback") != true,
                    let name = qualified(extended, module: nil)
                {
                    kept = kept.setting("targetFallback", .string(name))
                }
                relationships.append(kept)
            case (nil, nil):
                relationships.append(relationship)
            }
        }
        let (blockSymbols, extensions) = blocks.finish()
        graph = graph.setting("symbols", .array(kept + blockSymbols)).setting(
            "relationships", .array(relationships + extensions))
        return modules
    }

    /// A symbol's module and path, `FoundationNetworking.URLSession`: `module`, else the module its identifier starts
    /// in.
    private static func qualified(_ symbol: JSONValue, module: String?) -> String? {
        let named: String
        if let module {
            named = module
        } else {
            guard let mangled = symbol["identifier"]["precise"].stringValue?.strippingPrefix("s:"),
                let module = Mangled.context(mangled, constrained: false).module
            else { return nil }
            named = module
        }
        guard let path = symbol["pathComponents"].arrayValue else { return nil }
        return "\(named).\(path.compactMap(\.stringValue).joined(separator: "."))"
    }

    /// The extension blocks of the types left out that the package extends, one per type, by the type's identifier.
    private struct Blocks {
        private var blocks: [Bytes: (block: JSONValue, extension: JSONValue)] = [:]

        /// The identifier of `extended`'s extension block, made the first time: in `module`, else the module its
        /// identifier starts in. nil when neither names one.
        mutating func of(_ extended: JSONValue, module: String?) -> String? {
            guard let usr = extended["identifier"]["precise"].stringValue else { return nil }
            if let (block, _) = blocks[Bytes(usr)] {
                return block["identifier"]["precise"].stringValue
            }
            guard let name = qualified(extended, module: module), let (module, _) = name.splitOnce(".") else {
                return nil
            }
            let id = "s:e:\(usr)"
            var block: JSONObject = [
                "kind": .object(["identifier": "swift.extension", "displayName": "Extension"]),
                "identifier": .object(["precise": .string(id), "interfaceLanguage": "swift"]),
                "pathComponents": extended["pathComponents"],
                "names": .object(["title": extended["names"]["title"]]),
                "swiftExtension": .object([
                    "extendedModule": .string(module), "typeKind": extended["kind"]["identifier"],
                ]),
                "accessLevel": "public",
            ]
            if let generics = extended.objectValue?["swiftGenerics"] {
                block["swiftGenerics"] = generics
            }
            let `extension` = Rust.relationship("extensionTo", id, usr).setting("targetFallback", .string(name))
            blocks[Bytes(usr)] = (.object(block), `extension`)
            return id
        }

        /// The blocks' symbols and their `extensionTo` relationships, in order of the types' identifiers.
        func finish() -> ([JSONValue], [JSONValue]) {
            let ordered = blocks.keys.sorted().map { blocks[$0]! }
            return (ordered.map(\.block), ordered.map(\.extension))
        }
    }
}
