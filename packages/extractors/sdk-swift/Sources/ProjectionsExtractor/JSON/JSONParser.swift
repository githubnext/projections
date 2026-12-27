/// JSON that isn't one well-formed JSON value, and where it stops being one.
public struct JSONParseError: Error, Hashable, Sendable {
    /// What is wrong, and where: `Unexpected end of JSON at byte 21`.
    public let message: String
    /// The offset of the byte where it is wrong.
    public let offset: Int
}

extension JSONParseError: CustomStringConvertible {
    public var description: String {
        message
    }
}

/// A strict JSON parser (RFC 8259), as the Engine reads JSON: one value, an object's member named once, UTF-8 that is
/// well formed, numbers kept as written. A `\u` escape of a lone surrogate, which a Swift string can't hold, is U+FFFD.
struct JSONParser {
    let bytes: [UInt8]
    var at = 0
    private var depth = 0

    /// The deepest arrays and objects nest: past it, a document is refused rather than exhausting the stack.
    private static let maxDepth = 512

    private init(_ bytes: [UInt8]) {
        self.bytes = bytes
    }

    static func parse(_ bytes: [UInt8]) throws(JSONParseError) -> JSONValue {
        var parser = JSONParser(bytes)
        // A byte order mark isn't JSON's whitespace: the Engine refuses one, and so does this.
        parser.skipWhitespace()
        let value = try parser.value()
        parser.skipWhitespace()
        guard parser.at == bytes.count else {
            throw parser.error("Unexpected \(parser.shown) after the JSON value")
        }
        return value
    }

    private var shown: String {
        guard at < bytes.count else { return "end of JSON" }
        let byte = bytes[at]
        if byte >= 0x20, byte < 0x7f {
            return "character '\(Character(Unicode.Scalar(byte)))'"
        }
        return "byte 0x\(String(byte, radix: 16, uppercase: true))"
    }

    func error(_ message: String) -> JSONParseError {
        JSONParseError(message: "\(message) at byte \(at)", offset: at)
    }

    private mutating func skipWhitespace() {
        while at < bytes.count {
            switch bytes[at] {
            case UInt8(ascii: " "), UInt8(ascii: "\t"), UInt8(ascii: "\n"), UInt8(ascii: "\r"): at += 1
            default: return
            }
        }
    }

    private mutating func value() throws(JSONParseError) -> JSONValue {
        guard at < bytes.count else { throw error("Unexpected end of JSON") }
        switch bytes[at] {
        case UInt8(ascii: "{"): return .object(try object())
        case UInt8(ascii: "["): return .array(try array())
        case UInt8(ascii: "\""): return .string(try string())
        case UInt8(ascii: "t"): return try literal("true", .bool(true))
        case UInt8(ascii: "f"): return try literal("false", .bool(false))
        case UInt8(ascii: "n"): return try literal("null", .null)
        case UInt8(ascii: "-"), UInt8(ascii: "0")...UInt8(ascii: "9"): return .number(try number())
        default: throw error("Unexpected \(shown)")
        }
    }

    private mutating func literal(_ word: String, _ value: JSONValue) throws(JSONParseError) -> JSONValue {
        let expected = Array(word.utf8)
        guard bytes.count - at >= expected.count, Array(bytes[at..<at + expected.count]) == expected else {
            throw error("Unexpected \(shown)")
        }
        at += expected.count
        return value
    }

    private mutating func nested() throws(JSONParseError) {
        depth += 1
        if depth > JSONParser.maxDepth {
            throw error("JSON nested more than \(JSONParser.maxDepth) deep")
        }
    }

    private mutating func object() throws(JSONParseError) -> JSONObject {
        try nested()
        at += 1
        var object = JSONObject()
        skipWhitespace()
        if at < bytes.count, bytes[at] == UInt8(ascii: "}") {
            at += 1
            depth -= 1
            return object
        }
        while true {
            skipWhitespace()
            guard at < bytes.count, bytes[at] == UInt8(ascii: "\"") else {
                throw error("Expected a member's name, not \(shown)")
            }
            let start = at
            let name = try string()
            if object.contains(name) {
                at = start
                throw error("Duplicate member \(JSONWriter.quoted(name))")
            }
            skipWhitespace()
            guard at < bytes.count, bytes[at] == UInt8(ascii: ":") else {
                throw error("Expected ':' after a member's name, not \(shown)")
            }
            at += 1
            skipWhitespace()
            object[name] = try value()
            skipWhitespace()
            guard at < bytes.count else { throw error("Unexpected end of JSON") }
            if bytes[at] == UInt8(ascii: ",") {
                at += 1
            } else if bytes[at] == UInt8(ascii: "}") {
                at += 1
                depth -= 1
                return object
            } else {
                throw error("Expected ',' or '}' in an object, not \(shown)")
            }
        }
    }

    private mutating func array() throws(JSONParseError) -> [JSONValue] {
        try nested()
        at += 1
        var array: [JSONValue] = []
        skipWhitespace()
        if at < bytes.count, bytes[at] == UInt8(ascii: "]") {
            at += 1
            depth -= 1
            return array
        }
        while true {
            skipWhitespace()
            array.append(try value())
            skipWhitespace()
            guard at < bytes.count else { throw error("Unexpected end of JSON") }
            if bytes[at] == UInt8(ascii: ",") {
                at += 1
            } else if bytes[at] == UInt8(ascii: "]") {
                at += 1
                depth -= 1
                return array
            } else {
                throw error("Expected ',' or ']' in an array, not \(shown)")
            }
        }
    }

    private mutating func number() throws(JSONParseError) -> JSONNumber {
        let start = at
        while at < bytes.count, JSONParser.numberByte(bytes[at]) {
            at += 1
        }
        let text = Array(bytes[start..<at])
        guard JSONNumber.isNumber(text) else {
            at = start
            throw error("Invalid number")
        }
        return JSONNumber(checked: String(decoding: text, as: UTF8.self))
    }

    private static func numberByte(_ byte: UInt8) -> Bool {
        switch byte {
        case UInt8(ascii: "0")...UInt8(ascii: "9"), UInt8(ascii: "-"), UInt8(ascii: "+"), UInt8(ascii: "."),
            UInt8(ascii: "e"), UInt8(ascii: "E"):
            true
        default:
            false
        }
    }
}
