/// The module that declares a Swift symbol, read from its precise identifier (USR), a mangled name, as Swift's demangler
/// reads it.
enum Mangled {
    /// The kinds of nominal type a mangled context names, each after the type's identifier: class, struct, enum,
    /// protocol.
    static let nominalKinds: [UInt8] = Array("CVOP".utf8)

    /// What a mangled name's context says: the module it starts in, the module of the innermost extension it names, and
    /// whether it was read whole (an identifier that can't be read leaves it unknown).
    struct Context {
        var module: String?
        var `extension`: String?
        var whole: Bool
    }

    /// The context at the start of `mangled`: its module (`Swift` for the standard library's types, none for C and
    /// Objective-C), then the nominal types in it and the extensions of them, however they nest: each extension's
    /// module followed by `E`, or by a generic signature then `E` for a constrained one. That one is told by what follows
    /// its signature: more of the context, or, for a member of a `constrained` extension, the member's name.
    static func context(_ mangled: String, constrained: Bool) -> Context {
        var name = Reader(mangled)
        let module: String?
        switch name.peek() {
        case UInt8(ascii: "s"):
            name.at += 1
            module = "Swift"
        case UInt8(ascii: "S"):
            // `So` and `SC` are C and Objective-C; any other `S` is a standard library type, `Sc` two letters on.
            let second = name.byte(at: 1)
            let clang = second == UInt8(ascii: "o") || second == UInt8(ascii: "C")
            name.at += second == UInt8(ascii: "c") ? 3 : 2
            module = clang ? nil : "Swift"
        default:
            module = name.identifier()
        }
        var `extension`: String?
        while true {
            let identifier: String
            if name.peek() == UInt8(ascii: "A") {
                // A substitution: an identifier read before (`6LedgerAAC`, the type `Ledger.Ledger`), or a nominal type
                // the context goes on after. One that can't be read leaves the rest of the context unknown.
                switch name.substitution() {
                case .some(.some(let read)): identifier = read
                case .some(.none): continue
                case .none: return Context(module: module, extension: `extension`, whole: false)
                }
            } else {
                let digit = name.peek().map(Reader.isDigit) ?? false
                guard let read = name.identifier() else {
                    // An identifier there that can't be read (`digit`) leaves the rest of the context unknown.
                    return Context(module: module, extension: `extension`, whole: !digit)
                }
                identifier = read
            }
            if let kind = name.peek(), nominalKinds.contains(kind) {
                name.at += 1
                name.nominal()
            } else if name.peek() == UInt8(ascii: "E") {
                name.at += 1
                `extension` = identifier
            } else {
                switch name.afterSignature() {
                case .some((let after, true)):
                    `extension` = identifier
                    name = after
                case .some((_, false)) where constrained:
                    return Context(module: module, extension: identifier, whole: true)
                default:
                    return Context(module: module, extension: `extension`, whole: true)
                }
            }
        }
    }

    /// ``SwiftAPI/declaringModule(_:)`` of the symbol `usr` identifies, `constrained` when its extension has
    /// constraints.
    static func declaredIn(_ usr: String, constrained: Bool) -> String? {
        // An extension block is always of another module's type: one of conformances alone is identified by the type's
        // identifier and the protocol's (`s:e:s:20FoundationEssentials11JSONDecoderCs:9Alamofire11DataDecoderP`).
        let block = usr.startsBytes(with: "s:e:")
        guard let mangled = (usr.strippingPrefix("s:e:") ?? usr).strippingPrefix("s:") else { return nil }
        let context = context(mangled, constrained: constrained)
        if !context.whole {
            return nil
        } else if context.extension != nil {
            return context.extension
        } else if constrained || block {
            return nil
        } else {
            return context.module
        }
    }
}
