/// A JSON number, kept as the text it was written with, so a number read is written again exactly, however many digits
/// it has. Numbers compare by their exact value, never rounded to a `Double`: `1`, `1.0` and `1e0` are equal, and
/// `1e400` and `2e400`, or `0.1` and `0.10000000000000000001`, are not.
///
/// It also knows whether it is an integer or a double, as the extraction's writer needs to write one past JavaScript's
/// safe-integer range as an exact number (``exactNumberText``): one made from an `Int` or any other integer type, or
/// read from digits alone, is an integer; one made from a `Double`, or read with a fraction or an exponent, a double.
public struct JSONNumber: Hashable, Sendable {
    /// The number as JSON writes it.
    public let text: String

    /// Whether the number is an integer or a double, or an exact number's text held as given.
    let kind: Kind

    /// The number `value`, as JavaScript writes it.
    public init(_ value: Int) {
        text = String(value)
        kind = .integer
    }

    /// The number `value`, as JavaScript writes it (`1e+21`, `0.000001`, `100`): its shortest digits that read back as
    /// it. JSON has no infinity or NaN, so `value` must be finite.
    public init(_ value: Double) {
        precondition(value.isFinite, Words.say(Messages.numberNotFinite, ["value": String(describing: value)]))
        text = JSONNumber.javaScript(value)
        kind = .double
    }

    /// The number `text` writes, when it is one in JSON's grammar; else nil.
    public init?(text: String) {
        guard JSONNumber.isNumber(Array(text.utf8)) else { return nil }
        self.init(checked: text)
    }

    /// `text`, already checked as a JSON number: an integer when it is digits alone, else a double.
    init(checked text: String) {
        self.text = text
        kind =
            text.utf8.contains { $0 == UInt8(ascii: ".") || $0 == UInt8(ascii: "e") || $0 == UInt8(ascii: "E") }
            ? .double : .integer
    }

    /// `text`, an exact number's canonical text of the kind given.
    init(text: String, kind: Kind) {
        self.text = text
        self.kind = kind
    }

    /// The number as a `Double`, the nearest one when it has more digits than one holds.
    public var doubleValue: Double {
        Double(text) ?? 0
    }

    /// The number as an `Int` when it is a whole number an `Int` holds exactly (`3`, `3.0`, `3e0`); else nil.
    public var intValue: Int? {
        if let whole = Int(text) {
            return whole
        }
        let value = doubleValue
        guard value.rounded() == value, abs(value) < JSONNumber.exactIntegers else { return nil }
        return Int(value)
    }

    public static func == (left: JSONNumber, right: JSONNumber) -> Bool {
        left.text == right.text || left.exactValue == right.exactValue
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(exactValue)
    }

    /// The number's exact value, the same text for every way of writing it: its significant digits in exponent form
    /// (`1e+2` for `100`, `100.0` and `1e2`), or `0` for zero of either sign.
    private var exactValue: String {
        if let form = JSONNumber.exponentForm(text) {
            return form
        }
        let mantissa = text.utf8.prefix { $0 != UInt8(ascii: "e") && $0 != UInt8(ascii: "E") }
        let zero = !mantissa.contains { (UInt8(ascii: "1")...UInt8(ascii: "9")).contains($0) }
        // Otherwise an exponent too large to count, whose text is the only exact value there is.
        return zero ? "0" : text
    }

    /// The magnitude below which every whole `Double` is exact: 2^53.
    private static let exactIntegers = 9_007_199_254_740_992.0
}

extension JSONNumber: ExpressibleByIntegerLiteral {
    public init(integerLiteral value: Int) {
        self.init(value)
    }
}

extension JSONNumber: ExpressibleByFloatLiteral {
    public init(floatLiteral value: Double) {
        self.init(value)
    }
}

extension JSONNumber: CustomStringConvertible {
    public var description: String {
        text
    }
}

extension JSONNumber: Codable {
    public init(from decoder: any Decoder) throws {
        if let reader = decoder as? JSONValueDecoding {
            guard case .number(let number) = reader.value else {
                throw DecodingError.typeMismatch(
                    JSONNumber.self,
                    DecodingError.Context(
                        codingPath: decoder.codingPath,
                        debugDescription: "Expected a number, not \(reader.value.described)")
                )
            }
            self = number
            return
        }
        let container = try decoder.singleValueContainer()
        if let whole = try? container.decode(Int.self) {
            self.init(whole)
        } else {
            self.init(try container.decode(Double.self))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        if let writer = encoder as? JSONValueEncoding {
            writer.store(.number(self))
            return
        }
        var container = encoder.singleValueContainer()
        if let whole = Int(text) {
            try container.encode(whole)
        } else {
            try container.encode(doubleValue)
        }
    }
}
