/// What a stage promises the stages after it, which they may need (decision 0231): a value,
/// `<extractor>/guarantee/<name>`, and optionally checks of the context that say whether the promise holds. A library
/// exports its guarantees as static constants beside its stages' names, each documented with what holds once it's
/// given, and names each for that state (`internal-stripped`, not `strip`). Its value never equals a stage's name.
///
/// ```swift
/// public enum PublicAPI {
///     /// Leaves the internal declarations out.
///     public static let stageStrip = "typescript-public-api/strip"
///     /// The internal declarations are gone: no name starts with an underscore.
///     public static let internalStripped = Guarantee<[String]>("typescript-public-api", "internal-stripped")
///         .checked { names in !names.contains { $0.hasPrefix("_") } }
///
///     /// The strip stage (``stageStrip``), which gives ``internalStripped``.
///     public static func strip() -> Stage<[String]> {
///         Stage(stageStrip) { names in names.removeAll { $0.hasPrefix("_") } }.gives(internalStripped)
///     }
/// }
///
/// // A team's stage that relies on the internal declarations being gone, wherever it's put.
/// let report = Stage<[String]>("acme/report") { names in print(names) }.needs(PublicAPI.internalStripped)
/// ```
public struct Guarantee<Context>: Sendable {
    /// Its value: its extractor, `/guarantee/` and its name.
    public let value: String
    /// Its checks, each of which must hold: none, one, or those of the stage a replacement keeps them from.
    let checks: [@Sendable (Context) -> Bool]

    /// The guarantee `name` of the extractor `extractor`, each lowercase words joined by hyphens and starting with a
    /// letter (`typescript-public-api`, `internal-stripped`), without a check, for a guarantee a library names once: a
    /// name that isn't valid is a bug in it, so it traps, saying why. `Guarantee(validating:_:)` throws instead.
    public init(_ extractor: String, _ name: String) {
        if let failure = Guarantee.invalid(extractor, name) {
            preconditionFailure(failure)
        }
        self.init(value: "\(extractor)/guarantee/\(name)", checks: [])
    }

    /// The guarantee `name` of the extractor `extractor`, as `Guarantee(_:_:)` makes it, for a name that may not be
    /// valid.
    ///
    /// - Throws: ``ProtocolError``, with the SDK contract's words, when either isn't lowercase words joined by hyphens,
    ///   starting with a letter.
    public init(validating extractor: String, _ name: String) throws {
        if let failure = Guarantee.invalid(extractor, name) {
            throw ProtocolError(failure)
        }
        self.init(value: "\(extractor)/guarantee/\(name)", checks: [])
    }

    init(value: String, checks: [@Sendable (Context) -> Bool]) {
        self.value = value
        self.checks = checks
    }

    /// This guarantee, checked: once a stage that gives it has run, `check` says whether its promise holds of the
    /// context, and the run fails, naming the stage, when it doesn't. Give one where it's cheap and meaningful. Checked
    /// again, each check must hold.
    public func checked(_ check: @escaping @Sendable (Context) -> Bool) -> Guarantee {
        Guarantee(value: value, checks: checks + [check])
    }

    /// Whether each of its checks holds of `context`.
    func holds(_ context: Context) -> Bool {
        checks.allSatisfy { $0(context) }
    }

    /// The SDK contract's words when `extractor` or `name` isn't lowercase words joined by hyphens, starting with a
    /// letter, as a stage's namespace and name are; nil when both are.
    private static func invalid(_ extractor: String, _ name: String) -> String? {
        guard words(extractor), words(name) else {
            return Words.say(Messages.guaranteeName, ["extractor": extractor, "name": name])
        }
        return nil
    }

    /// Whether `text` is lowercase words joined by hyphens, the first starting with a letter.
    private static func words(_ text: String) -> Bool {
        let lowercase = UInt8(ascii: "a")...UInt8(ascii: "z")
        let digits = UInt8(ascii: "0")...UInt8(ascii: "9")
        guard let first = text.utf8.first, lowercase.contains(first) else { return false }
        return text.utf8.split(separator: UInt8(ascii: "-"), omittingEmptySubsequences: false).allSatisfy { word in
            !word.isEmpty && word.allSatisfy { lowercase.contains($0) || digits.contains($0) }
        }
    }
}
