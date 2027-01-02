import Foundation
import ProjectionsExtractor

// Reading symbol graphs as JSON, as the Rust built-in read them: a missing member is null, numbers are read only as the
// integers they are written as, and strings compare, hash and sort by their UTF-8 bytes, never by Swift's canonical
// equivalence.

extension JSONValue {
    /// The member `name` of this object; null when it isn't an object or has none.
    subscript(name: String) -> JSONValue {
        objectValue?[name] ?? .null
    }

    /// The items of this array; none when it isn't one.
    var items: [JSONValue] {
        arrayValue ?? []
    }

    /// The non-negative integer this number is written as (`3`, not `3.0` or `-3`), or nil.
    var unsigned: UInt64? {
        guard let text = numberValue?.text, text.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        return UInt64(text)
    }

    /// The integer this number is written as (`0` or `-2`, not `0.0`), or nil.
    var integer: Int64? {
        guard let text = numberValue?.text, !text.contains("."), !text.contains("e"), !text.contains("E") else {
            return nil
        }
        return Int64(text)
    }

    /// Whether this is the string `text`, by its bytes.
    func isString(_ text: String) -> Bool {
        stringValue.map { $0.utf8.elementsEqual(text.utf8) } ?? false
    }

    /// This object with its member `name` set to `value`; this value unchanged when it isn't an object.
    func setting(_ name: String, _ value: JSONValue) -> JSONValue {
        guard var object = objectValue else { return self }
        object[name] = value
        return .object(object)
    }

    /// This value as Rust's `serde_json` writes it compactly: its members in byte order of their names.
    var serdeCompact: String {
        switch self {
        case .null: "null"
        case .bool(let value): value ? "true" : "false"
        case .number(let number): number.text
        case .string(let text): Rust.serdeString(text)
        case .array(let items): "[" + items.map(\.serdeCompact).joined(separator: ",") + "]"
        case .object(let object):
            "{"
                + object.keys.sorted(by: Bytes.precedes).map { Rust.serdeString($0) + ":" + object[$0]!.serdeCompact }
                .joined(separator: ",") + "}"
        }
    }
}

/// A string compared, hashed and sorted by its UTF-8 bytes, as Rust's `String` is in a `BTreeMap` or `BTreeSet`.
struct Bytes: Hashable, Comparable, Sendable, CustomStringConvertible {
    let text: String

    init(_ text: String) {
        self.text = text
    }

    static func == (left: Bytes, right: Bytes) -> Bool {
        left.text.utf8.elementsEqual(right.text.utf8)
    }

    static func < (left: Bytes, right: Bytes) -> Bool {
        precedes(left.text, right.text)
    }

    func hash(into hasher: inout Hasher) {
        for byte in text.utf8 {
            hasher.combine(byte)
        }
        hasher.combine(0xFF as UInt8)
    }

    var description: String {
        text
    }

    /// Whether `left` comes before `right` in byte order.
    static func precedes(_ left: String, _ right: String) -> Bool {
        left.utf8.lexicographicallyPrecedes(right.utf8)
    }

    /// Whether `left` and `right` are the same bytes.
    static func same(_ left: String, _ right: String) -> Bool {
        left.utf8.elementsEqual(right.utf8)
    }
}

extension Sequence where Element == String {
    /// Whether it holds `text`, by its bytes.
    func containsBytes(_ text: String) -> Bool {
        contains { Bytes.same($0, text) }
    }
}

extension String {
    /// This string without `prefix`, compared by bytes, or nil when it doesn't start with it.
    func strippingPrefix(_ prefix: String) -> String? {
        guard utf8.starts(with: prefix.utf8) else { return nil }
        return String(decoding: utf8.dropFirst(prefix.utf8.count), as: UTF8.self)
    }

    /// This string without `suffix`, compared by bytes, or nil when it doesn't end with it.
    func strippingSuffix(_ suffix: String) -> String? {
        guard utf8.count >= suffix.utf8.count, utf8.suffix(suffix.utf8.count).elementsEqual(suffix.utf8) else {
            return nil
        }
        return String(decoding: utf8.dropLast(suffix.utf8.count), as: UTF8.self)
    }

    /// Whether it starts with `prefix`, by bytes.
    func startsBytes(with prefix: String) -> Bool {
        utf8.starts(with: prefix.utf8)
    }

    /// Whether it ends with `suffix`, by bytes.
    func endsBytes(with suffix: String) -> Bool {
        utf8.count >= suffix.utf8.count && utf8.suffix(suffix.utf8.count).elementsEqual(suffix.utf8)
    }

    /// Whether it holds `part`, by bytes.
    func containsBytes(_ part: String) -> Bool {
        byteOffset(of: part) != nil
    }

    /// The parts before and after the first `separator`, by bytes, as Rust's `split_once`.
    func splitOnce(_ separator: String) -> (String, String)? {
        guard let range = byteRange(of: separator, last: false) else { return nil }
        return (
            String(decoding: Array(utf8)[..<range.lowerBound], as: UTF8.self),
            String(decoding: Array(utf8)[range.upperBound...], as: UTF8.self)
        )
    }

    /// The parts before and after the last `separator`, by bytes, as Rust's `rsplit_once`.
    func splitLast(_ separator: String) -> (String, String)? {
        guard let range = byteRange(of: separator, last: true) else { return nil }
        return (
            String(decoding: Array(utf8)[..<range.lowerBound], as: UTF8.self),
            String(decoding: Array(utf8)[range.upperBound...], as: UTF8.self)
        )
    }

    /// The byte offset of the first (or `last`) occurrence of `part`, as Rust's `find` and `rfind`.
    func byteOffset(of part: String, last: Bool = false) -> Int? {
        byteRange(of: part, last: last)?.lowerBound
    }

    private func byteRange(of part: String, last: Bool) -> Range<Int>? {
        let bytes = Array(utf8)
        let needle = Array(part.utf8)
        guard needle.count <= bytes.count else { return nil }
        let starts = Array(0...(bytes.count - needle.count))
        for start in last ? starts.reversed() : starts where bytes[start..<start + needle.count].elementsEqual(needle) {
            return start..<start + needle.count
        }
        return nil
    }

    /// The bytes from `start` to `end`, as text.
    func bytes(_ start: Int, _ end: Int) -> String {
        String(decoding: Array(utf8)[start..<end], as: UTF8.self)
    }

    /// This string without leading and trailing white space, as Rust's `trim` (Unicode's `White_Space`).
    var trimmed: String {
        let scalars = Array(unicodeScalars)
        guard let first = scalars.firstIndex(where: { !$0.properties.isWhitespace }),
            let last = scalars.lastIndex(where: { !$0.properties.isWhitespace })
        else { return "" }
        var text = String.UnicodeScalarView()
        text.append(contentsOf: scalars[first...last])
        return String(text)
    }

    /// This string without leading white space, as Rust's `trim_start`.
    var trimmedStart: String {
        let scalars = Array(unicodeScalars)
        guard let first = scalars.firstIndex(where: { !$0.properties.isWhitespace }) else { return "" }
        var text = String.UnicodeScalarView()
        text.append(contentsOf: scalars[first...])
        return String(text)
    }
}

extension Array {
    /// The array sorted by `key`, keeping the order of elements with equal keys, as Rust's `sort_by_key`.
    func stablySorted<Key: Comparable>(by key: (Element) -> Key) -> [Element] {
        enumerated().sorted { left, right in
            let (a, b) = (key(left.element), key(right.element))
            return a < b || (!(b < a) && left.offset < right.offset)
        }.map(\.element)
    }
}

extension Array where Element: Equatable {
    /// The array without consecutive repeats, as Rust's `dedup`.
    func withoutRepeats() -> [Element] {
        var kept: [Element] = []
        for element in self where kept.last != element {
            kept.append(element)
        }
        return kept
    }
}

/// An optional key that sorts `nil` first, as Rust's `Option` does.
struct OptionalKey<Wrapped: Comparable>: Comparable {
    let value: Wrapped?

    static func < (left: OptionalKey, right: OptionalKey) -> Bool {
        switch (left.value, right.value) {
        case (nil, nil): false
        case (nil, _): true
        case (_, nil): false
        case (let left?, let right?): left < right
        }
    }

    static func == (left: OptionalKey, right: OptionalKey) -> Bool {
        !(left < right) && !(right < left)
    }
}

/// What the Rust built-in wrote as Rust writes it, so the extraction is the same.
enum Rust {
    /// `text` as `serde_json` writes a string: `"`, `\`, and control characters escaped, the rest as it is.
    static func serdeString(_ text: String) -> String {
        var written = "\""
        for scalar in text.unicodeScalars {
            switch scalar {
            case "\"": written += "\\\""
            case "\\": written += "\\\\"
            case "\n": written += "\\n"
            case "\r": written += "\\r"
            case "\t": written += "\\t"
            case "\u{08}": written += "\\b"
            case "\u{0C}": written += "\\f"
            case _ where scalar.value < 0x20: written += String(format: "\\u%04x", scalar.value)
            default: written.unicodeScalars.append(scalar)
            }
        }
        return written + "\""
    }

    /// `text` as Rust's `{:?}` writes a string: quoted, `"`, `\` and control characters escaped, and a character that
    /// isn't printable or extends a grapheme as `\u{…}`.
    static func debugString(_ text: String) -> String {
        var written = "\""
        for scalar in text.unicodeScalars {
            switch scalar {
            case "\"": written += "\\\""
            case "\\": written += "\\\\"
            case "\n": written += "\\n"
            case "\r": written += "\\r"
            case "\t": written += "\\t"
            case "\0": written += "\\0"
            case _ where scalar.properties.isGraphemeExtend || !printable(scalar):
                written += "\\u{" + String(scalar.value, radix: 16) + "}"
            default: written.unicodeScalars.append(scalar)
            }
        }
        return written + "\""
    }

    /// Whether Rust prints `scalar` as it is: not a control, format, surrogate, private use, unassigned or separator
    /// character other than the space.
    private static func printable(_ scalar: Unicode.Scalar) -> Bool {
        if scalar == " " {
            return true
        }
        switch scalar.properties.generalCategory {
        case .control, .format, .surrogate, .privateUse, .unassigned, .lineSeparator, .paragraphSeparator,
            .spaceSeparator:
            return false
        default:
            return true
        }
    }

    /// `text` percent-encoded as the Rust SDK's IDs are: every byte but ASCII letters, digits and `-_.!~*'()` as `%XX`.
    static func percent(_ text: String) -> String {
        var encoded = ""
        for byte in text.utf8 {
            let character = Character(Unicode.Scalar(byte))
            if byte < 0x80, character.isLetter || character.isNumber || "-_.!~*'()".contains(character) {
                encoded.append(character)
            } else {
                encoded += String(format: "%%%02X", byte)
            }
        }
        return encoded
    }

    /// A relationship as the Rust SDK's `relationship` makes one: its ID the percent-encoded kind and ends.
    static func relationship(_ kind: String, _ from: String, _ to: String) -> JSONValue {
        .object([
            "id": .string([kind, from, to].map(percent).joined(separator: ":")),
            "kind": .string(kind),
            "from": .string(from),
            "to": .string(to),
            "confidence": "authoritative",
        ])
    }
}
