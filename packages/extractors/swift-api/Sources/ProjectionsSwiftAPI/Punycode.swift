/// Swift's Punycode, which mangles an identifier with characters outside ASCII (`Café` as `Caf_dma`): RFC 3492 with `_`
/// as the delimiter and digits `a` to `z` then `A` to `J`, as Swift's demangler decodes it.
enum Punycode {
    /// The digits' base.
    private static let base: UInt32 = 36
    /// The least threshold of a digit.
    private static let tMin: UInt32 = 1
    /// The greatest threshold of a digit.
    private static let tMax: UInt32 = 26
    /// The bias adaptation's skew.
    private static let skew: UInt32 = 38
    /// The first bias adaptation's damping.
    private static let damp: UInt32 = 700
    /// The bias before the first adaptation.
    private static let initialBias: UInt32 = 72
    /// The first code point outside the basic ones.
    private static let initialN: UInt32 = 128
    /// Where Swift maps an ASCII character that can't be in a symbol, which it encodes as one outside ASCII.
    private static let nonSymbolBase: UInt32 = 0xD800
    /// How many code points from ``nonSymbolBase`` stand for ASCII characters.
    private static let nonSymbolRange: UInt32 = 0x80

    /// A digit's value: `a` to `z` are 0 to 25, `A` to `J` 26 to 35.
    private static func digit(_ byte: UInt8) -> UInt32? {
        switch byte {
        case UInt8(ascii: "a")...UInt8(ascii: "z"): UInt32(byte - UInt8(ascii: "a"))
        case UInt8(ascii: "A")...UInt8(ascii: "J"): UInt32(byte - UInt8(ascii: "A")) + 26
        default: nil
        }
    }

    /// The bias after a delta.
    private static func adapt(_ delta: UInt32, _ points: UInt32, first: Bool) -> UInt32 {
        var delta = first ? delta / damp : delta / 2
        delta += delta / points
        var k: UInt32 = 0
        while delta > ((base - tMin) * tMax) / 2 {
            delta /= base - tMin
            k += base
        }
        return k + ((base - tMin + 1) * delta) / (delta + skew)
    }

    /// The identifier `encoded` mangles; nil when it isn't valid Punycode.
    static func decode(_ encoded: [UInt8]) -> String? {
        let delimiter = encoded.lastIndex(of: UInt8(ascii: "_"))
        let basic = delimiter.map { Array(encoded[..<$0]) } ?? []
        var rest = delimiter.map { Array(encoded[($0 + 1)...]) } ?? encoded
        if basic.contains(where: { $0 >= 0x80 }) {
            return nil
        }
        var points = basic.map(UInt32.init)
        var (n, i, bias) = (initialN, UInt32(0), initialBias)
        while !rest.isEmpty {
            let old = i
            var weight: UInt32 = 1
            var k = base
            while true {
                guard let byte = rest.first else { return nil }
                rest.removeFirst()
                guard let value = digit(byte) else { return nil }
                let (product, productOverflow) = value.multipliedReportingOverflow(by: weight)
                let (sum, sumOverflow) = i.addingReportingOverflow(product)
                guard !productOverflow, !sumOverflow else { return nil }
                i = sum
                let threshold = min(max(k > bias ? k - bias : 0, tMin), tMax)
                if value < threshold {
                    break
                }
                let (next, overflow) = weight.multipliedReportingOverflow(by: base - threshold)
                guard !overflow else { return nil }
                weight = next
                k += base
            }
            let count = UInt32(points.count) + 1
            bias = adapt(i - old, count, first: old == 0)
            let (next, overflow) = n.addingReportingOverflow(i / count)
            guard !overflow else { return nil }
            n = next
            i %= count
            if n < initialN {
                return nil
            }
            points.insert(n, at: Int(i))
            i += 1
        }
        var text = String.UnicodeScalarView()
        for point in points {
            let point = (nonSymbolBase..<nonSymbolBase + nonSymbolRange).contains(point) ? point - nonSymbolBase : point
            guard let scalar = Unicode.Scalar(point) else { return nil }
            text.append(scalar)
        }
        return String(text)
    }
}
