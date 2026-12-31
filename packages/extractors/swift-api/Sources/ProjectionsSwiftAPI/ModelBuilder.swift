import ProjectionsExtractor

/// Building the entities: one per symbol, or one for the declarations that share a path, merged.
extension Model {
    /// One declaration of a symbol entity: its fragments, its own contract, the constraints of the extension that
    /// declares it and where it is.
    struct Declaration {
        let fragments: JSONValue
        let contract: JSONValue
        let constraints: [String]
        let evidence: [JSONValue]
        /// Its file, line and column, to put declarations in source order.
        let at: (uri: String, line: UInt64, character: UInt64)?
    }

    struct Builder {
        var entities: [Bytes: JSONValue] = [:]
        /// Every declaration of each symbol entity.
        var declarations: [Bytes: [Declaration]] = [:]
        var relationships: [JSONValue] = []
        let sources: Sources

        init(sources: Sources) {
            self.sources = sources
        }

        mutating func entity(
            id: String, kind: String, label: String, signature: String, contract: JSONObject, evidence: JSONValue?
        ) {
            var entity: JSONObject = [
                "id": .string(id), "kind": .string(kind), "label": .string(label),
                "data": .object(["signature": .string(signature), "contract": .object(contract)]),
                "confidence": "authoritative",
            ]
            if let evidence {
                entity["evidence"] = evidence
            }
            entities[Bytes(id)] = .object(entity)
        }

        /// A symbol's entity. Declarations that share a path, such as overloads or a property declared in several
        /// constrained extensions, are one entity (see ``Model/merge(_:_:)``); an extension block's conformances go to
        /// the extension already there.
        mutating func symbol(_ id: String, _ symbol: Symbol, _ facts: SymbolContract.Facts) {
            if Bytes.same(symbol.kind, "swift.extension") {
                return `extension`(id, symbol, facts)
            }
            guard let contract = SymbolContract.contract(symbol.value, facts) else { return }
            let text = Fragments.text(symbol.value["declarationFragments"])
            let evidence = evidence(symbol.value)
            if entities[Bytes(id)] == nil {
                let kind = SymbolContract.declaration(symbol.kind)?.kind ?? "function"
                let label = symbol.value["names"]["title"].stringValue ?? ""
                entity(
                    id: id, kind: kind, label: label, signature: text, contract: contract.objectValue ?? [:],
                    evidence: evidence)
            }
            declarations[Bytes(id), default: []].append(
                Declaration(
                    fragments: symbol.value["declarationFragments"], contract: contract,
                    constraints: SymbolContract.extensionConstraints(symbol.value), evidence: evidence?.items ?? [],
                    at: location(symbol.value)))
        }

        /// The entities, each built from all its declarations, in order of ID, and the relationships drawn.
        func finish() -> ([JSONValue], [JSONValue]) {
            var entities = entities
            for (id, declarations) in declarations {
                let ordered = declarations.stablySorted { declaration in
                    LocationKey(declaration.at)
                }
                if let entity = entities[id], ordered.count >= 2 {
                    entities[id] = merge(entity, ordered)
                }
            }
            return (entities.keys.sorted().map { entities[$0]! }, relationships)
        }

        private mutating func `extension`(_ id: String, _ symbol: Symbol, _ facts: SymbolContract.Facts) {
            let extended =
                "\(symbol.value["swiftExtension"]["extendedModule"].stringValue ?? "").\(symbol.path)"
            var existing =
                entities[Bytes(id)]
                ?? .object([
                    "id": .string(id), "kind": "extension", "label": .string("extension \(extended)"),
                    "confidence": "authoritative",
                    "data": .object([
                        "signature": .string("extension \(extended)"),
                        "contract": .object([
                            "declaration": "implementation", "term": "extension", "visibility": "public",
                            "type": .object(["text": .string(extended)]),
                        ]),
                    ]),
                ])
            let contract = existing["data"]["contract"]
            let supertypes = sortedSupertypes(contract["supertypes"].items + facts.supertypes)
            if !supertypes.isEmpty {
                let conformances = supertypes.compactMap { $0["type"].stringValue }
                let data = existing["data"].setting("contract", contract.setting("supertypes", .array(supertypes)))
                    .setting("signature", .string("extension \(extended): \(conformances.joined(separator: ", "))"))
                existing = existing.setting("data", data)
            }
            entities[Bytes(id)] = existing
        }

        private func evidence(_ symbol: JSONValue) -> JSONValue? {
            guard let uri = symbol["location"]["uri"].stringValue, let absolute = sources.absolute,
                let relative = Fragments.uriPath(uri)?.strippingPrefix(absolute)?.strippingPrefix("/"),
                let line = symbol["location"]["position"]["line"].unsigned
            else { return nil }
            let source =
                sources.base.isEmpty || Bytes.same(sources.base, ".") ? relative : "\(sources.base)/\(relative)"
            return [
                .object([
                    "kind": "source", "source": .string(source),
                    "location": .object(["line": .number(JSONNumber(Int(line) + 1))]),
                ])
            ]
        }
    }

    /// A declaration's place, for sorting as Rust sorts `(at.is_none(), at)`: located ones first, by file, line and
    /// column.
    struct LocationKey: Comparable {
        let located: (uri: Bytes, line: UInt64, character: UInt64)?

        init(_ at: (uri: String, line: UInt64, character: UInt64)?) {
            located = at.map { (Bytes($0.uri), $0.line, $0.character) }
        }

        static func < (left: LocationKey, right: LocationKey) -> Bool {
            switch (left.located, right.located) {
            case (nil, _): false
            case (_, nil): true
            case (let a?, let b?): (a.uri, a.line, a.character) < (b.uri, b.line, b.character)
            }
        }

        static func == (left: LocationKey, right: LocationKey) -> Bool {
            !(left < right) && !(right < left)
        }
    }

    /// An entity of several declarations. Its signature has a line for each, with the constraints of its extension that
    /// not every declaration shares in its `where` clause, so each line says which extension it is in. Its contract
    /// holds the facts every declaration shares (the first one's kind), each declaration's `signatures`, and each
    /// declaration's own contract in `native.declarations`.
    static func merge(_ entity: JSONValue, _ declarations: [Declaration]) -> JSONValue {
        let shared = declarations[0].constraints.filter { constraint in
            declarations.allSatisfy { $0.constraints.containsBytes(constraint) }
        }
        let lines = declarations.map { declaration in
            // As the compiler prints constraints in declarations: `S : Sequence`.
            let own = declaration.constraints.filter { !shared.containsBytes($0) }.map { constraint in
                if let (lhs, rhs) = constraint.splitOnce(": "), !constraint.containsBytes(" == ") {
                    return "\(lhs) : \(rhs)"
                }
                return constraint
            }
            return Fragments.constrained(declaration.fragments, own)
        }
        let contracts = declarations.map(\.contract)
        var contract = common(contracts, kept: ["declaration", "term", "visibility"])
        if contracts[0].objectValue?.contains("signatures") == true {
            contract["signatures"] = .array(contracts.flatMap { $0["signatures"].arrayValue ?? [] })
        }
        let natives = contracts.map { $0.objectValue?["native"] ?? .null }
        var native = common(natives, kept: [])
        native["declarations"] = .array(contracts)
        contract["native"] = .object(native)
        var merged = entity.setting(
            "data", .object(["signature": .string(lines.joined(separator: "\n")), "contract": .object(contract)]))
        let evidence = declarations.flatMap(\.evidence)
        if !evidence.isEmpty {
            merged = merged.setting("evidence", .array(evidence))
        }
        return merged
    }

    static func location(_ symbol: JSONValue) -> (uri: String, line: UInt64, character: UInt64)? {
        let location = symbol["location"]
        guard let uri = location["uri"].stringValue, let line = location["position"]["line"].unsigned,
            let character = location["position"]["character"].unsigned
        else { return nil }
        return (uri, line, character)
    }

    /// The members of the first object that every object has with the same value, and the first one's `kept` members
    /// whatever the others have.
    static func common(_ objects: [JSONValue], kept: [String]) -> JSONObject {
        guard let first = objects[0].objectValue else { return [:] }
        return JSONObject(
            first.keys.filter { key in
                kept.containsBytes(key) || objects.allSatisfy { $0.objectValue?[key] == first[key] }
            }.map { ($0, first[$0]!) })
    }
}
