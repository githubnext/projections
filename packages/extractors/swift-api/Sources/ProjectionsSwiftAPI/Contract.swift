import ProjectionsExtractor

/// The language-neutral contract of one symbol.
enum SymbolContract {
    /// What the symbol's relationships say about it.
    struct Facts {
        /// A protocol requirement, and whether it is `@objc optional`.
        var requirement: Bool?
        /// A protocol extension implements it by default.
        var defaulted = false
        /// What it derives from or conforms to.
        var supertypes: [JSONValue] = []
        /// The generic parameters its parent declares, which aren't its own.
        var inherited: [String] = []
        /// The type a constructor creates.
        var owner: String?
    }

    /// The `api/v0` declaration and the entity kind for a symbol graph kind.
    static func declaration(_ identifier: String) -> (declaration: String, kind: String)? {
        switch identifier {
        case "swift.class": ("class", "class")
        case "swift.struct": ("struct", "struct")
        case "swift.enum": ("enum", "enum")
        case "swift.protocol": ("interface", "protocol")
        case "swift.typealias": ("alias", "typealias")
        case "swift.associatedtype": ("associated-type", "associatedtype")
        case "swift.func": ("function", "function")
        case "swift.func.op": ("function", "operator")
        case "swift.method", "swift.type.method": ("method", "method")
        case "swift.init": ("constructor", "init")
        case "swift.property", "swift.type.property": ("property", "property")
        case "swift.var": ("variable", "variable")
        case "swift.enum.case": ("variant", "case")
        case "swift.subscript", "swift.type.subscript": ("index", "subscript")
        case "swift.macro": ("macro", "macro")
        default: nil
        }
    }

    /// Whether `identifier` is exactly one of the kinds ``declaration(_:)`` knows, compared by its bytes.
    private static func known(_ identifier: String) -> String? {
        // Swift's `switch` on strings compares by canonical equivalence; a kind is ASCII, so bytes decide.
        identifier.utf8.allSatisfy { $0 < 0x80 } ? identifier : nil
    }

    static func contract(_ symbol: JSONValue, _ facts: Facts) -> JSONValue? {
        guard let identifier = symbol["kind"]["identifier"].stringValue.flatMap(known),
            let (declaration, _) = declaration(identifier)
        else { return nil }
        let declared = symbol["declarationFragments"]
        var contract: JSONObject = [
            "declaration": .string(declaration),
            "term": .string(identifier.strippingPrefixes("swift.")),
            "visibility": "public",
        ]
        let open = symbol["accessLevel"].isString("open")
        func flag(_ name: String, _ value: Bool) {
            if value {
                contract[name] = .bool(true)
            }
        }
        flag("static", identifier.startsBytes(with: "swift.type.") || identifier == "swift.func.op")
        flag("abstract", facts.requirement != nil && !facts.defaulted)
        flag("optional", facts.requirement == true)
        flag("sealed", identifier == "swift.class" && !open)
        // A stored `var` shows no accessor block and can be assigned; a computed or protocol property shows `{ get }`
        // when it can't be.
        let accessors = Fragments.text(declared).splitOnce(" {")?.1
        let getterOnly = accessors.map { $0.containsBytes("get") && !$0.containsBytes("set") } ?? false
        let readonly =
            (declaration == "property" || declaration == "variable")
            && (Fragments.hasKeyword(declared, "let") || getterOnly)
        flag("readonly", readonly)
        let typed: String? =
            switch declaration {
            case "property", "variable", "associated-type": Fragments.declaredType(declared)
            case "alias": Fragments.aliased(declared)
            default: nil
            }
        if let typed {
            contract["type"] = .object(["text": .string(typed)])
        }
        let attributes = attributes(symbol)
        if !attributes.isEmpty {
            contract["attributes"] = .array(attributes.map(JSONValue.string))
        }
        let typeParameters = typeParameters(symbol, facts.inherited)
        if ["function", "method", "constructor", "index"].contains(declaration) {
            contract["signatures"] = [signature(symbol, facts, typeParameters)]
        } else if !typeParameters.isEmpty {
            contract["typeParameters"] = .array(typeParameters)
        }
        if !facts.supertypes.isEmpty {
            contract["supertypes"] = .array(facts.supertypes)
        }
        let native = native(symbol, open: open)
        if !native.isEmpty {
            contract["native"] = .object(native)
        }
        return .object(contract)
    }

    /// Attributes the declaration shows, and its availability as `@available(…)`.
    private static func attributes(_ symbol: JSONValue) -> [String] {
        var attributes = Fragments.attributes(symbol["declarationFragments"])
        for availability in symbol["availability"].items {
            var parts = [availability["domain"].stringValue ?? "*"]
            for (field, word) in [
                ("introduced", "introduced"), ("deprecated", "deprecated"), ("obsoleted", "obsoleted"),
            ] {
                guard let version = availability[field].objectValue else { continue }
                let numbers = ["major", "minor", "patch"].compactMap { version[$0]?.unsigned }.map(String.init)
                parts.append("\(word): \(numbers.joined(separator: "."))")
            }
            if availability["isUnconditionallyDeprecated"].boolValue == true {
                parts.append("deprecated")
            }
            if availability["isUnconditionallyUnavailable"].boolValue == true {
                parts.append("unavailable")
            }
            for field in ["message", "renamed"] {
                if let text = availability[field].stringValue {
                    parts.append("\(field): \(Rust.debugString(text))")
                }
            }
            attributes.append("@available(\(parts.joined(separator: ", ")))")
        }
        return attributes
    }

    /// The symbol's own generic parameters, each with its conformance and superclass constraints.
    private static func typeParameters(_ symbol: JSONValue, _ inherited: [String]) -> [JSONValue] {
        let generics = symbol["swiftGenerics"]
        return generics["parameters"].items.compactMap { $0["name"].stringValue }
            .filter { !inherited.containsBytes($0) }
            .map { name in
                let constraints = generics["constraints"].items
                    .filter { $0["lhs"].isString(name) && !$0["kind"].isString("sameType") }
                    .compactMap { $0["rhs"].stringValue }
                return .object(["name": .string(name), "constraints": .array(constraints.map(JSONValue.string))])
            }
    }

    private static func signature(_ symbol: JSONValue, _ facts: Facts, _ typeParameters: [JSONValue]) -> JSONValue {
        let function = symbol["functionSignature"]
        let shown = Fragments.parameters(symbol["declarationFragments"])
        let parameters: [JSONValue] = function["parameters"].items.enumerated().map { at, parameter in
            let seen = at < shown.count ? shown[at] : Fragments.Shown()
            let text = Fragments.text(parameter["declarationFragments"])
            let typed = (text.splitOnce(": ")?.1 ?? text).trimmed
            var value: JSONObject = [
                "name": parameter["name"], "type": .object(["text": .string(typed)]),
                "optional": .bool(seen.defaultValue != nil), "variadic": .bool(seen.variadic),
                "passing": .string(seen.byReference ? "ref" : "value"),
            ]
            if let fallback = seen.defaultValue {
                value["default"] = .string(fallback)
            }
            return .object(value)
        }
        let returns: String
        if let owner = facts.owner, symbol["kind"]["identifier"].isString("swift.init") {
            returns = owner
        } else {
            let text = Fragments.text(function["returns"])
            returns = text.isEmpty || Bytes.same(text, "()") ? "Void" : text
        }
        var signature: JSONObject = [
            "parameters": .array(parameters), "returns": .object(["text": .string(returns)]),
        ]
        if !typeParameters.isEmpty {
            signature["typeParameters"] = .array(typeParameters)
        }
        return .object(signature)
    }

    /// Facts only Swift's rules read: `open`, effects, mutation and constraints.
    private static func native(_ symbol: JSONValue, open: Bool) -> JSONObject {
        let declared = symbol["declarationFragments"]
        var native = JSONObject()
        if open && !symbol["kind"]["identifier"].isString("swift.class") {
            native["open"] = .bool(true)
        }
        for keyword in [
            "async", "throws", "rethrows", "mutating", "final", "indirect", "convenience", "required", "nonisolated",
        ] where Fragments.hasKeyword(declared, keyword) {
            native[keyword] = .bool(true)
        }
        // Its generics' same-type constraints (their conformances are in `typeParameters`) and every constraint of the
        // extension that declares it.
        var constraints = symbol["swiftGenerics"]["constraints"].items.filter { $0["kind"].isString("sameType") }
            .compactMap(constraint)
        for constraint in extensionConstraints(symbol) where !constraints.containsBytes(constraint) {
            constraints.append(constraint)
        }
        if !constraints.isEmpty {
            native["where"] = .array(constraints.map(JSONValue.string))
        }
        return native
    }

    /// The constraints of the extension that declares a symbol, as Swift writes them: `Value == Bool`, `Value: Hashable`.
    static func extensionConstraints(_ symbol: JSONValue) -> [String] {
        symbol["swiftExtension"]["constraints"].items.compactMap(constraint)
    }

    private static func constraint(_ constraint: JSONValue) -> String? {
        guard let lhs = constraint["lhs"].stringValue, let rhs = constraint["rhs"].stringValue,
            let kind = constraint["kind"].stringValue
        else { return nil }
        return Bytes.same(kind, "sameType") ? "\(lhs) == \(rhs)" : "\(lhs): \(rhs)"
    }
}
