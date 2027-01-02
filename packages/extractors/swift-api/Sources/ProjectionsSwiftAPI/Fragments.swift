import ProjectionsExtractor

/// Declaration fragments: the declaration as the compiler prints it, as tokens with kinds (`keyword`, `identifier`,
/// `typeIdentifier`, `text`, …).
enum Fragments {
    /// What the declaration's parameter list shows about each parameter.
    struct Shown: Equatable {
        var defaultValue: String?
        var variadic = false
        var byReference = false
    }

    private static func fragments(_ value: JSONValue) -> [(kind: String, spelling: String)] {
        value.items.map { ($0["kind"].stringValue ?? "", $0["spelling"].stringValue ?? "") }
    }

    /// A symbol graph location's `file://` URI as the path it names, `/`-separated: `/work/app/a.swift`, or, on Windows,
    /// `C:/dev/a.swift` (Swift writes `file:///C:/dev/a.swift`, the drive's path after the URL's own `/`). nil for
    /// another kind of URI.
    static func uriPath(_ uri: String) -> String? {
        guard let path = uri.strippingPrefix("file://") else { return nil }
        let drive = Array(path.utf8)
        if drive.count > 2, drive[0] == UInt8(ascii: "/"), Character(Unicode.Scalar(drive[1])).isASCII,
            Character(Unicode.Scalar(drive[1])).isLetter, drive[2] == UInt8(ascii: ":")
        {
            return path.bytes(1, drive.count)
        }
        return path
    }

    /// The fragments as source text.
    static func text(_ value: JSONValue) -> String {
        fragments(value).map(\.spelling).joined()
    }

    static func hasKeyword(_ value: JSONValue, _ keyword: String) -> Bool {
        fragments(value).contains { Bytes.same($0.kind, "keyword") && Bytes.same($0.spelling, keyword) }
    }

    /// The declaration with more `where` constraints: after its own `where` clause's, or in a new clause, and before a
    /// property's or subscript's accessors (`{ get }`), where Swift writes the clause.
    static func constrained(_ value: JSONValue, _ constraints: [String]) -> String {
        let text = text(value)
        if constraints.isEmpty {
            return text
        }
        let end = text.utf8.count
        let accessors = text.endsBytes(with: " }") ? (text.byteOffset(of: " { ", last: true) ?? end) : end
        let (head, tail) = (text.bytes(0, accessors), text.bytes(accessors, end))
        let joiner = hasKeyword(value, "where") ? ", " : " where "
        return head + joiner + constraints.joined(separator: ", ") + tail
    }

    /// Attributes the declaration shows, such as `@discardableResult` or `@MainActor`.
    static func attributes(_ value: JSONValue) -> [String] {
        fragments(value).filter { Bytes.same($0.kind, "attribute") }.map(\.spelling)
    }

    /// The text after the declared name: from its identifier fragment on, or, for an initializer or subscript, whose
    /// keyword is its name, from that.
    static func afterName(_ value: JSONValue) -> String {
        var seen = false
        var out = ""
        for (kind, spelling) in fragments(value) {
            if seen {
                out += spelling
            } else if Bytes.same(kind, "identifier")
                || (Bytes.same(kind, "keyword") && (Bytes.same(spelling, "init") || Bytes.same(spelling, "subscript")))
            {
                seen = true
            }
        }
        return out
    }

    /// A property's, variable's or case's type: what follows `name:` up to an accessor block or initial value.
    static func declaredType(_ value: JSONValue) -> String? {
        guard let rest = afterName(value).trimmedStart.strippingPrefix(":") else { return nil }
        let end = rest.byteOffset(of: " {") ?? rest.byteOffset(of: " =") ?? rest.utf8.count
        let typed = rest.bytes(0, end).trimmed
        return typed.isEmpty ? nil : typed
    }

    /// What a type alias names: what follows `=`.
    static func aliased(_ value: JSONValue) -> String? {
        guard let (_, aliased) = afterName(value).splitOnce("=") else { return nil }
        return aliased.trimmed
    }
}
