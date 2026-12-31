import ProjectionsExtractor

/// Where a source file is, for evidence: the package's absolute directory as the compiler saw it, and the same
/// directory relative to the repository.
public struct Sources: Hashable, Sendable {
    /// The package's directory as the compiler saw it, `/`-separated, when its graphs were dumped here.
    public var absolute: String?
    /// The package's directory relative to the repository (`"."` for its root): what evidence paths start with.
    public var base: String

    /// Sources at `base` in the repository, at `absolute` on disk when known.
    public init(absolute: String? = nil, base: String = "") {
        self.absolute = absolute
        self.base = base
    }
}

/// Symbol graphs to `api/v0`: each public symbol of the selected modules, with its declaration and contract, under its
/// module or the type it is a member of. Members a module adds to another module's types are grouped under an
/// extension of that type.
enum Model {
    /// Conformances every type has implicitly, which say nothing about its API.
    private static let implicit = ["Swift.Copyable", "Swift.Escapable", "Swift.SendableMetatype"]

    /// A symbol's key: the module whose graph declares it, and its precise identifier. Two modules' graphs can both
    /// hold a symbol (one module re-exports another), each with that module's own relationships.
    struct Key: Hashable, Comparable {
        let module: Bytes
        let usr: Bytes

        init(_ module: String, _ usr: String) {
            (self.module, self.usr) = (Bytes(module), Bytes(usr))
        }

        static func < (left: Key, right: Key) -> Bool {
            left.module < right.module || (left.module == right.module && left.usr < right.usr)
        }
    }

    /// One symbol and the module whose graph declares it.
    struct Symbol {
        let module: String
        let value: JSONValue

        var path: String {
            value["pathComponents"].items.compactMap(\.stringValue).joined(separator: ".")
        }

        var kind: String {
            value["kind"]["identifier"].stringValue ?? ""
        }

        /// Its ID: `swift:Ledger.Entry.init(amount:kind:)`; for an extension of a type the graph doesn't have, from
        /// another module, and the extension's members, `swift:Ledger/extension LedgerCore.Amount.description`.
        /// `inGraph` says whether the type it is a member of is in the graph, as a type a module re-exports
        /// (`@_exported import`) is.
        func id(inGraph: Bool) -> String {
            if let extended = value["swiftExtension"]["extendedModule"].stringValue, !Bytes.same(extended, module),
                !inGraph
            {
                return "swift:\(module)/extension \(extended).\(path)"
            }
            return "swift:\(module).\(path)"
        }
    }

    /// The `api/v0` entities and relationships of `modules`' public symbols in `graphs`: a declaration for each,
    /// contained by its module or the type it is a member of, with its contract facts.
    static func api(_ graphs: [JSONValue], modules: [String], sources: Sources) throws -> (
        entities: [JSONValue], relationships: [JSONValue]
    ) {
        let selected = Set(modules.map(Bytes.init))
        var symbols: [Key: Symbol] = [:]
        var relationships: [(module: String, relationship: JSONValue)] = []
        for graph in graphs {
            let module = graph["module"]["name"].stringValue ?? ""
            guard selected.contains(Bytes(module)) else { continue }
            if graph["metadata"]["formatVersion"]["major"].integer != 0 {
                throw Extractor.fail(
                    "The symbol graphs are in a format this extractor doesn't read: generate them with a Swift compiler that writes format 0.x",
                    first: Diagnostic(
                        "Unsupported symbol graph format \(graph["metadata"]["formatVersion"].serdeCompact); expected 0.x"
                    )
                )
            }
            for value in graph["symbols"].items {
                if let usr = value["identifier"]["precise"].stringValue {
                    symbols[Key(module, usr)] = Symbol(module: module, value: value)
                }
            }
            relationships += graph["relationships"].items.map { (module, $0) }
        }
        var builder = Builder(sources: sources)
        for module in modules.map(Bytes.init).sorted().withoutRepeats().map(\.text) {
            builder.entity(
                id: "swift:\(module)", kind: "module", label: module, signature: "module \(module)",
                contract: ["declaration": "module", "term": "module", "visibility": "public"], evidence: nil)
        }
        let known = facts(symbols, relationships)
        func id(of key: Key) -> String? {
            guard let symbol = symbols[key] else { return nil }
            let parent = known.parents[key].flatMap { symbols[$0] }
            return symbol.id(inGraph: parent.map { !Bytes.same($0.kind, "swift.extension") } ?? false)
        }
        for key in symbols.keys.sorted() where !known.defaults.contains(key) {
            let symbol = symbols[key]!
            let own = id(of: key) ?? ""
            let parentID = known.parents[key].flatMap(id(of:)) ?? "swift:\(symbol.module)"
            builder.relationships.append(Rust.relationship("contains", parentID, own))
            var facts = known.of(key)
            let parent = known.parents[key].flatMap { symbols[$0] }
            facts.inherited = parent.map { genericNames($0.value) } ?? []
            facts.owner = parent?.path
            builder.symbol(own, symbol, facts)
        }
        let (entities, drawn) = builder.finish()
        var seen: Bytes?
        let deduplicated = drawn.stablySorted { OptionalKey(value: $0["id"].stringValue.map(Bytes.init)) }.filter {
            let id = $0["id"].stringValue.map(Bytes.init)
            defer { seen = id }
            return seen == nil || id != seen
        }
        return (entities, deduplicated)
    }

    private static func genericNames(_ value: JSONValue) -> [String] {
        value["swiftGenerics"]["parameters"].items.compactMap { $0["name"].stringValue }
    }

    /// What each module's relationships say about its symbols.
    struct Known {
        var parents: [Key: Key] = [:]
        var requirements: [Key: Bool] = [:]
        var defaulted: Set<Key> = []
        /// Default implementations, which aren't separate API.
        var defaults: Set<Key> = []
        var supertypes: [Key: [JSONValue]] = [:]

        func of(_ key: Key) -> SymbolContract.Facts {
            SymbolContract.Facts(
                requirement: requirements[key], defaulted: defaulted.contains(key),
                supertypes: supertypes[key] ?? [])
        }
    }

    private static func facts(_ symbols: [Key: Symbol], _ relationships: [(module: String, relationship: JSONValue)])
        -> Known
    {
        var known = Known()
        for (module, relationship) in relationships {
            guard let from = relationship["source"].stringValue, let to = relationship["target"].stringValue else {
                continue
            }
            let (source, target) = (Key(module, from), Key(module, to))
            switch relationship["kind"].stringValue ?? "" {
            case let kind where Bytes.same(kind, "memberOf"):
                known.parents[source] = target
            case let kind where Bytes.same(kind, "requirementOf") || Bytes.same(kind, "optionalRequirementOf"):
                known.parents[source] = target
                known.requirements[source] = Bytes.same(kind, "optionalRequirementOf")
            case let kind where Bytes.same(kind, "defaultImplementationOf"):
                known.defaulted.insert(target)
                known.defaults.insert(source)
            case let kind where Bytes.same(kind, "conformsTo") || Bytes.same(kind, "inheritsFrom"):
                let name =
                    symbols[target].map { "\($0.module).\($0.path)" } ?? relationship["targetFallback"].stringValue
                guard let name, !implicit.containsBytes(name) else { continue }
                let isProtocol = symbols[source].map { Bytes.same($0.kind, "swift.protocol") } ?? false
                let relation = Bytes.same(kind, "inheritsFrom") || isProtocol ? "extends" : "implements"
                known.supertypes[source, default: []].append(
                    .object(["relation": .string(relation), "type": .string(name)]))
            default:
                break
            }
        }
        for (key, supertypes) in known.supertypes {
            known.supertypes[key] = sortedSupertypes(supertypes)
        }
        return known
    }

    /// `supertypes` in order of their type, without repeats.
    static func sortedSupertypes(_ supertypes: [JSONValue]) -> [JSONValue] {
        supertypes.stablySorted { OptionalKey(value: $0["type"].stringValue.map(Bytes.init)) }.withoutRepeats()
    }
}
