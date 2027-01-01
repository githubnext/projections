import Foundation
import Testing

@testable import ProjectionsExtractor

@Suite(.watched) struct JSONTests {
    @Test func refusesAMemberNamedTwice() {
        #expect(throws: JSONParseError.self) { try JSONValue.parse(#"{"a": 1, "a": 2}"#) }
    }

    @Test func keepsMembersApartThatAreCanonicallyEquivalent() throws {
        let value = try JSONValue.parse("{\"\u{E9}\": 1, \"e\u{301}\": 2}")
        #expect(value.objectValue?.count == 2)
    }

    @Test func refusesWhatIsNotOneValue() {
        for text in ["", "{", "[1,]", "01", "1.", "\"\u{1}\"", "{} {}", "\u{FEFF}{}", "nul", "[1 2]"] {
            #expect(throws: JSONParseError.self, "\(text)") { try JSONValue.parse(text) }
        }
    }

    @Test func keepsNumbersAsWritten() throws {
        let text = #"{"big":123456789012345678901234567890,"exact":0.10000000000000000555111512312578,"e":1E+2}"#
        #expect(try JSONValue.parse(text).json == text)
    }

    @Test func writesNumbersAsJavaScriptDoes() {
        let written: [(Double, String)] = [
            (0, "0"), (-0.0, "0"), (1, "1"), (-1.5, "-1.5"), (100, "100"), (0.1, "0.1"), (1e21, "1e+21"),
            (1e20, "100000000000000000000"), (1e-7, "1e-7"), (0.000001, "0.000001"), (123.456, "123.456"),
            (Double.leastNonzeroMagnitude, "5e-324"), (1.7976931348623157e308, "1.7976931348623157e+308"),
            (2.5e-10, "2.5e-10"),
        ]
        for (value, text) in written {
            #expect(JSONNumber(value).text == text, "\(value)")
        }
    }

    @Test func writesStringsAsJavaScriptDoes() {
        let written = #""a\"\\\b\f\n\r\t\u0001"# + "\u{7F}é😀/\""
        #expect(JSONValue.string("a\"\\\u{8}\u{C}\n\r\t\u{1}\u{7F}é😀/").json == written)
    }

    @Test func readsSurrogatePairsAndRefusesLoneSurrogates() throws {
        #expect(try JSONValue.parse(#""\ud83d\ude00""#) == "😀")
        for text in [#""\ud83d""#, #""\ude00""#, #""\ud83dx""#, #""\ud83d\u0041""#] {
            #expect(throws: JSONParseError.self, "\(text)") { try JSONValue.parse(text) }
        }
    }

    @Test func comparesNumbersByValue() {
        #expect(JSONValue.parse(text: "1") == JSONValue.parse(text: "1.0"))
        #expect(JSONValue.parse(text: "[1e2]") == [100])
        #expect(JSONNumber(text: "-0.0") == 0)
        // Exactly, never rounded to a Double: past its range, below it, or with more digits than it has.
        let unequal = [
            ("1e400", "2e400"), ("1e-400", "0"), ("0.1", "0.10000000000000000001"),
            ("18446744073709551615", "18446744073709551616"),
        ]
        for (left, right) in unequal {
            #expect(JSONNumber(text: left) != JSONNumber(text: right), "\(left) \(right)")
            #expect(Set([JSONNumber(text: left), JSONNumber(text: right)]).count == 2)
        }
        #expect(JSONNumber(exactNumber: "1e+400") != JSONNumber(exactNumber: "2e+400"))
        #expect(JSONNumber(exactNumber: "1e+400") == JSONNumber(text: "10e399"))
        // However large the exponent.
        #expect(JSONNumber(text: "1e100000000000000000000") == JSONNumber(text: "10e99999999999999999999"))
        #expect(JSONNumber(text: "1e-100000000000000000000") != JSONNumber(text: "10e-99999999999999999999"))
        #expect(JSONNumber(text: "0.01e-99999999999999999999") == JSONNumber(text: "1e-100000000000000000001"))
    }

    @Test func refusesNestingPastItsDepth() {
        let deep = String(repeating: "[", count: 600) + String(repeating: "]", count: 600)
        #expect(throws: JSONParseError.self) { try JSONValue.parse(deep) }
        // As deep as it reads, on a test thread's stack, which Windows keeps small: the parser doesn't recurse.
        let deepest = String(repeating: "[{\"a\":", count: 256) + "1" + String(repeating: "}]", count: 256)
        #expect(throws: Never.self) { try JSONValue.parse(deepest) }
    }
}

extension JSONValue {
    fileprivate static func parse(text: String) -> JSONValue? {
        try? parse(text)
    }
}

@Suite(.watched) struct RecordTests {
    @Test func keepsFieldsItDoesNotKnowAndWritesThemBack() throws {
        let text = #"{"id":"a","kind":"k","label":"A","future":{"x":[1,null]},"previousIds":["b"]}"#
        let entity = try JSONValue.parse(text).decode(as: Entity.self)
        #expect(entity.previousIDs == ["b"])
        #expect(entity.unknownFields["future"] == ["x": [1, nil]])
        #expect(try JSONValue(encoding: entity) == JSONValue.parse(text))
    }

    @Test func keepsMapKeysApartThatAreCanonicallyEquivalent() throws {
        let text =
            "{\"protocolVersion\":0,\"schema\":\"graph/v0\",\"entities\":[],\"relationships\":[],"
            + "\"correspondence\":{\"\u{E9}\":[\"a\"],\"e\u{301}\":[\"b\"]}}"
        let extraction = try JSONValue.parse(text).decode(as: Extraction.self)
        #expect(extraction.correspondence?.count == 2)
        #expect(
            try JSONValue(encoding: extraction).objectValue?["correspondence"]
                == JSONValue.parse(text).objectValue?["correspondence"])
    }

    @Test func encodesAndDecodesA128BitInteger() throws {
        struct Wide: Codable, Equatable {
            let id: UInt128
            let offsets: [Int128]
        }
        let wide = Wide(id: .max, offsets: [.min, 0])
        let json = try JSONValue(encoding: wide)
        #expect(
            json.json
                == #"{"id":340282366920938463463374607431768211455,"offsets":[-170141183460469231731687303715884105728,0]}"#
        )
        #expect(try json.decode(as: Wide.self) == wide)
        #expect(try JSONValue(encoding: UInt128.max).decode(as: UInt128.self) == .max)
    }

    @Test func refusesANumberAFloatingPointTypeHoldsOnlyAsAnInfinity() throws {
        #expect(throws: DecodingError.self) { try JSONValue.parse("1e400").decode(as: Double.self) }
        #expect(throws: DecodingError.self) { try JSONValue.parse("1e100").decode(as: Float.self) }
        #expect(try JSONValue.parse("1e100").decode(as: Double.self) == 1e100)
    }

    @Test func encodesAnObjectOfManyMembersInTimeLinearInItsSize() throws {
        let members = Dictionary(uniqueKeysWithValues: (0..<50_000).map { ("key \($0)", $0) })
        let started = Date()
        #expect(try JSONValue(encoding: members).objectValue?.count == 50_000)
        #expect(Date().timeIntervalSince(started) < 10)
    }

    @Test func keepsAbsentAndNullApart() throws {
        let null = try JSONValue.parse(#"{"namespace":null}"#).decode(as: Database.TableData.self)
        let absent = try JSONValue.parse("{}").decode(as: Database.TableData.self)
        #expect(null.namespace == .some(nil))
        #expect(absent.namespace == nil)
        #expect(try JSONValue(encoding: null).json == #"{"namespace":null}"#)
        #expect(try JSONValue(encoding: absent).json == "{}")
    }

    @Test func holdsAnEnumValueThisReleaseDoesNotKnow() throws {
        let entity = try JSONValue.parse(#"{"id":"a","kind":"k","label":"A","confidence":"guessed"}"#)
            .decode(as: Entity.self)
        #expect(entity.confidence?.rawValue == "guessed")
        #expect(Entity(id: "a", kind: "k", label: "A", confidence: .derived).confidence == "derived")
    }

    @Test func drawsADomainItemWithItsData() throws {
        let column = try Database.column(
            id: "column:users.id", label: "id", data: .init(type: "int", databaseType: "integer", primaryKey: true))
        #expect(column.kind == "column")
        #expect(column.data == ["type": "int", "databaseType": "integer", "primaryKey": true])
    }

    @Test func comparesStringsByTheirCodeUnits() {
        let composed = JSONValue.string("\u{E9}")
        let decomposed = JSONValue.string("e\u{301}")
        #expect(composed != decomposed)
        #expect(Set([composed, decomposed]).count == 2)
        #expect(JSONValue.array([composed]) != JSONValue.array([decomposed]))
        #expect(composed == .string("\u{E9}"))
    }

    @Test func refusesANumberJSONCannotHold() {
        #expect(throws: EncodingError.self) { try JSONValue(encoding: Tolerance(absolute: .infinity)) }
    }
}
