// A number as an exact number writes it ("Exact numbers" in the extractions contract): an integer outside
// ±(2^53 − 1), or an integer-valued double of that magnitude, which JavaScript, where every host and renderer reads
// extractions, would round.
extension JSONNumber {
    /// What a number is, which decides the exact number a writer writes it as.
    enum Kind: Sendable {
        /// An integer: its text is its decimal digits.
        case integer
        /// A double: one Swift held, or a JSON number written with a fraction or an exponent.
        case double
        /// An exact number's canonical text that no `Double` writes (`1e+400`, or more digits than a double has), read
        /// back as given and written again unchanged.
        case held
    }

    /// The number an exact number's canonical text stands for, as a reader reads `{"exactNumber": text}` back: an
    /// integer's digits as an integer, of any size, and a double's exponent form as the `Double` it writes, or held as
    /// given when no `Double` writes it (`1e+400`). Nil when the text isn't canonical (`"n/a"`, `"007"`, `"1E+20"`),
    /// so the object holds no exact number.
    public init?(exactNumber text: String) {
        if JSONNumber.isCanonicalInteger(text) {
            // "-0" matches the canonical pattern (the extraction schema's $defs/exactNumber), and every SDK reads it
            // as zero.
            if let value = Int(text) {
                self.init(value)
            } else {
                self.init(text: text, kind: .integer)
            }
        } else if JSONNumber.isCanonicalDouble(text) {
            // A text past a double's range either way (`1e+400`, or `1e-400`, which underflows to zero) is held.
            let value = Double(text) ?? .infinity
            if value.isFinite, value != 0, JSONNumber.exponential(value) == text {
                self.init(value)
            } else {
                self.init(text: text, kind: .held)
            }
        } else {
            return nil
        }
    }

    /// The canonical text an extraction writes this number in as an exact number, when it is one the Engine can't
    /// hold: an integer outside ±(2^53 − 1) as its digits, and an integer-valued double of that magnitude in exponent
    /// form, as ECMAScript's `Number#toExponential()` writes it (`1e+308`, `9.223372036854776e+18`), so an integer and a
    /// double never share a text. A double's text is written from the value it reads as, however it was spelled
    /// (`9.2233720368547758e+18` as `9.223372036854776e+18`), or, past a double's range, from its own digits (`1E400`
    /// as `1e+400`); one `JSONNumber(exactNumber:)` held is its text. Nil for any other number.
    public var exactNumberText: String? {
        switch kind {
        case .integer:
            return JSONNumber.isSafe(integer: text) ? nil : text
        case .double:
            let value = doubleValue
            if !value.isFinite {
                return JSONNumber.exponentForm(text)
            } else if value.rounded(.towardZero) == value, value.magnitude > JSONNumber.maxSafeInteger {
                return JSONNumber.exponential(value)
            } else {
                return nil
            }
        case .held:
            return text
        }
    }

    /// The largest integer JavaScript holds exactly, `Number.MAX_SAFE_INTEGER`, as the Engine checks numbers.
    static let maxSafeInteger = 9_007_199_254_740_991.0

    /// Whether `text`, an integer's digits, is within JavaScript's safe-integer range.
    private static func isSafe(integer text: String) -> Bool {
        // Past an Int's 64 bits, it is past the safe range too.
        guard let value = Int(text) else { return false }
        return Double(value.magnitude) <= maxSafeInteger
    }

    /// Whether `text` is an integer's text as an exact number writes it.
    private static func isCanonicalInteger(_ text: String) -> Bool {
        text.wholeMatch(of: /-?(?:0|[1-9][0-9]*)/) != nil
    }

    /// Whether `text` is a double's text as an exact number writes it, as ECMAScript's `Number#toExponential()` does.
    private static func isCanonicalDouble(_ text: String) -> Bool {
        text.wholeMatch(of: /-?[1-9](?:\.[0-9]*[1-9])?e[+-](?:0|[1-9][0-9]*)/) != nil
    }

    /// A finite, nonzero `value` as ECMAScript's `Number#toExponential()` writes it, from Swift's shortest round-trip
    /// digits.
    static func exponential(_ value: Double) -> String {
        exponentForm(String(describing: value)) ?? String(describing: value)
    }

    /// A number's text in exponent form as ECMAScript's `Number#toExponential()` writes a double: its significant
    /// digits, one before the point, and a signed exponent (`10E399` as `1e+400`, `9007199254740992.0` as
    /// `9.007199254740992e+15`), however large its exponent (`1E99999999999999999999` as `1e+99999999999999999999`).
    /// Nil for zero.
    static func exponentForm(_ text: String) -> String? {
        let negative = text.hasPrefix("-")
        let unsigned = negative ? text.dropFirst() : Substring(text)
        let parts = unsigned.split(maxSplits: 1, whereSeparator: { $0 == "e" || $0 == "E" })
        guard let mantissa = parts.first else { return nil }
        let whole = mantissa.prefix { $0 != "." }
        let all = whole + mantissa.dropFirst(whole.count + 1)
        let significant = all.drop { $0 == "0" }
        guard !significant.isEmpty else { return nil }
        let power = shifted(parts.count > 1 ? parts[1] : "0", by: whole.count - 1 - (all.count - significant.count))
        var places = Substring(significant)
        while places.last == "0" {
            places.removeLast()
        }
        let head = places.count == 1 ? String(places) : String(places.prefix(1)) + "." + places.dropFirst()
        return (negative ? "-" : "") + head + "e" + (power.hasPrefix("-") ? power : "+" + power)
    }

    /// The decimal digits of `exponent`, a JSON number's exponent of any size (`+400`, `-0012`,
    /// `99999999999999999999`), plus `shift`, signed with `-` when negative: `400`, `-12`.
    private static func shifted(_ exponent: Substring, by shift: Int) -> String {
        let negative = exponent.hasPrefix("-")
        let magnitude = exponent.drop { $0 == "+" || $0 == "-" }.drop { $0 == "0" }
        if magnitude.count < maxIntExponentDigits {
            // An Int holds it, and its sum with a shift no longer than the text.
            let value = Int(magnitude) ?? 0
            return String((negative ? -value : value) + shift)
        }
        // Past an Int, the exponent's magnitude is larger than any shift, so the sign is the exponent's and the shift
        // moves its magnitude toward or away from zero.
        var digits = magnitude.compactMap(\.wholeNumberValue)
        var carry = negative ? -shift : shift
        var at = digits.count - 1
        while carry != 0 {
            if at < 0 {
                digits.insert(0, at: 0)
                at = 0
            }
            let total = digits[at] + carry
            let digit = (total % 10 + 10) % 10
            digits[at] = digit
            carry = (total - digit) / 10
            at -= 1
        }
        let written = digits.drop { $0 == 0 }.map(String.init).joined()
        return (negative ? "-" : "") + written
    }

    /// How many digits an exponent has below which an `Int` holds it, with room to add a shift.
    private static let maxIntExponentDigits = 18
}
