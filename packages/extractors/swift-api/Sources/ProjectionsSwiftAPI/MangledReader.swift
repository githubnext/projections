extension Mangled {
    /// Reads identifiers from a Swift mangled name as Swift's demangler does, with the words their substitutions refer
    /// to.
    struct Reader {
        /// The most words a mangled name's word substitutions refer to, as Swift's demangler keeps them.
        private static let maxWords = 26

        let text: [UInt8]
        var at = 0
        var words: [String] = []
        /// What substitutions (`AA`) refer to, in order: each identifier read, and each nominal type (nil).
        var substitutions: [String?] = []

        init(_ text: String) {
            self.text = Array(text.utf8)
        }

        static func isDigit(_ byte: UInt8) -> Bool {
            (UInt8(ascii: "0")...UInt8(ascii: "9")).contains(byte)
        }

        static func isLetter(_ byte: UInt8) -> Bool {
            isLowercase(byte) || isUppercase(byte)
        }

        static func isLowercase(_ byte: UInt8) -> Bool {
            (UInt8(ascii: "a")...UInt8(ascii: "z")).contains(byte)
        }

        static func isUppercase(_ byte: UInt8) -> Bool {
            (UInt8(ascii: "A")...UInt8(ascii: "Z")).contains(byte)
        }

        func peek() -> UInt8? {
            byte(at: 0)
        }

        /// The byte `offset` past the cursor, if any.
        func byte(at offset: Int) -> UInt8? {
            at + offset < text.count ? text[at + offset] : nil
        }

        mutating func natural() -> Int? {
            let start = at
            while let byte = peek(), Reader.isDigit(byte) {
                at += 1
            }
            return Int(String(decoding: text[start..<at], as: UTF8.self))
        }

        /// The identifier at the cursor (``literal()``), which later substitutions can refer to.
        mutating func identifier() -> String? {
            guard let identifier = literal() else { return nil }
            substitutions.append(identifier)
            return identifier
        }

        /// Records the nominal type just read, which later substitutions can refer to.
        mutating func nominal() {
            substitutions.append(nil)
        }

        /// An identifier's text: a run-length string, after `0` word substitutions and strings, or after `00` a
        /// Punycode one (``Punycode/decode(_:)``). nil for anything else.
        private mutating func literal() -> String? {
            guard let first = peek(), Reader.isDigit(first) else { return nil }
            var substituting = first == UInt8(ascii: "0")
            if substituting {
                at += 1
                if peek() == UInt8(ascii: "0") {
                    at += 1
                    return punycoded()
                }
            }
            var identifier = ""
            while true {
                while substituting, let letter = peek(), Reader.isLetter(letter) {
                    at += 1
                    let index: Int
                    if Reader.isLowercase(letter) {
                        index = Int(letter - UInt8(ascii: "a"))
                    } else {
                        substituting = false
                        index = Int(letter - UInt8(ascii: "A"))
                    }
                    guard index < words.count else { return nil }
                    identifier += words[index]
                }
                if peek() == UInt8(ascii: "0") {
                    at += 1
                    break
                }
                guard let length = natural(), length > 0, at + length <= text.count,
                    let literal = String(validating: text[at..<at + length], as: UTF8.self)
                else { return nil }
                at += length
                identifier += literal
                remember(literal)
                if !substituting {
                    break
                }
            }
            return identifier.isEmpty ? nil : identifier
        }

        /// A Punycode identifier's length and text, a `_` after the length aside, decoded; its words aren't
        /// remembered.
        private mutating func punycoded() -> String? {
            guard let length = natural(), length > 0 else { return nil }
            if peek() == UInt8(ascii: "_") {
                at += 1
            }
            guard at + length <= text.count, String(validating: text[at..<at + length], as: UTF8.self) != nil else {
                return nil
            }
            let encoded = Array(text[at..<at + length])
            at += length
            return Punycode.decode(encoded)
        }

        /// Adds the words of a literal string to those substitutions refer to: runs of two characters or more, split
        /// at underscores and where an uppercase letter follows one that isn't.
        private mutating func remember(_ literal: String) {
            let bytes = Array(literal.utf8)
            var start: Int?
            for index in 0...bytes.count {
                let byte = index < bytes.count ? bytes[index] : nil
                if let from = start, Reader.endsWord(byte, after: bytes[index - 1]) {
                    if index - from >= 2, words.count < Reader.maxWords {
                        words.append(String(decoding: bytes[from..<index], as: UTF8.self))
                    }
                    start = nil
                }
                if start == nil, let byte, !Reader.isDigit(byte), byte != UInt8(ascii: "_") {
                    start = index
                }
            }
        }

        /// Whether `byte` (nil at the end) ends a word after `previous`.
        private static func endsWord(_ byte: UInt8?, after previous: UInt8) -> Bool {
            guard let byte, byte != UInt8(ascii: "_") else { return true }
            return !isUppercase(previous) && isUppercase(byte)
        }
    }
}
