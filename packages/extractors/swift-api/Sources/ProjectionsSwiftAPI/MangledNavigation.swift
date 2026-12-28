/// Moving through a mangled name's context: its substitutions, and past a constrained extension's generic signature.
extension Mangled.Reader {
    /// What the substitution at the cursor (`A`, then `_` for the first, a number and `_` for a later one, or a
    /// capital letter, `AA` for the first) refers to: an identifier, or `.some(nil)` for a nominal type. nil
    /// outside where one can be read: one of several substitutions together (`AaB`), or one beyond those read.
    mutating func substitution() -> String?? {
        guard peek() == UInt8(ascii: "A") else { return nil }
        at += 1
        guard let next = peek() else { return nil }
        let index: Int
        if next == UInt8(ascii: "_") {
            at += 1
            index = 0
        } else if Mangled.Reader.isUppercase(next) {
            at += 1
            index = Int(next - UInt8(ascii: "A"))
        } else if Mangled.Reader.isDigit(next) {
            guard let number = natural(), number < substitutions.count, peek() == UInt8(ascii: "_") else {
                return nil
            }
            at += 1
            index = number + 1
        } else {
            return nil
        }
        return index < substitutions.count ? .some(substitutions[index]) : nil
    }

    /// After an identifier, where a constrained extension's generic signature ends (its `l`, then the extension's
    /// `E`), read past its identifiers whole, and whether the context goes on there (an identifier then a nominal
    /// type's kind or `E`, rather than a member's name). nil where no signature ends, or one can't be read.
    func afterSignature() -> (Mangled.Reader, Bool)? {
        var probe = self
        while let byte = probe.peek() {
            if Mangled.Reader.isDigit(byte) {
                guard probe.identifier() != nil else { return nil }
            } else if byte == UInt8(ascii: "l"), probe.byte(at: 1) == UInt8(ascii: "E") {
                probe.at += 2
                var next = probe
                let continues =
                    next.identifier() != nil
                    && next.peek().map { Mangled.nominalKinds.contains($0) || $0 == UInt8(ascii: "E") } ?? false
                return (probe, continues)
            } else if byte == UInt8(ascii: "S") {
                // A standard library type, two letters (`Si`), or three after `Sc`.
                probe.at += probe.byte(at: 1) == UInt8(ascii: "c") ? 3 : 2
            } else {
                probe.at += 1
            }
        }
        return nil
    }
}
