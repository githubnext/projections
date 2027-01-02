/// The writer for numbers past JavaScript's safe-integer range and the objects that look like the form it writes them
/// in ("Exact numbers" and "Reserved forms" in the extractions contract), and the reader that reads them back.
enum ExactNumbers {
    /// The reserved name of an exact number.
    static let name = "exactNumber"

    /// The character that escapes a real object that looks like a reserved form.
    static let escape = "~"

    /// `document`, a finished extraction, as the Engine holds it: in its items' `data` and its `metadata`, each one-key
    /// object whose key is `exactNumber` after any `~` escaped with one more `~`, whatever its value, then each number
    /// past JavaScript's safe-integer range (``JSONNumber/exactNumberText``) as an exact number,
    /// `{"exactNumber": "<text>"}`. `data` and `metadata` themselves are never forms.
    static func written(_ document: JSONObject) -> JSONObject {
        freeForm(document, value)
    }

    /// `document`, an extraction a writer wrote, as its extractor held it: in its items' `data` and its `metadata`, each
    /// value ``decoded(_:)``. `data` and `metadata` themselves are never forms.
    static func read(_ document: JSONObject) -> JSONObject {
        freeForm(document, decoded)
    }

    /// `document` with `each` done to each value of its items' `data` and its `metadata`.
    private static func freeForm(_ document: JSONObject, _ each: (JSONValue) -> JSONValue) -> JSONObject {
        var output = document
        for listed in ["entities", "relationships"] {
            if let items = document.array(listed) {
                output[listed] = .array(items.map { item($0, each) })
            }
        }
        if let metadata = document.object("metadata") {
            output["metadata"] = .object(fields(metadata, each))
        }
        return output
    }

    /// `value` as an extractor holds it, read back from what a writer wrote (a generated value the generation store
    /// replays): each exact number as the number it is (``JSONNumber/init(exactNumber:)``), which ``written(_:)``
    /// writes back as it was, and each escaped key with one `~` less. An `exactNumber` object whose text isn't
    /// canonical (`"n/a"`, `"007"`, `"1E+20"`) holds no number: it is an ordinary object.
    static func decoded(_ value: JSONValue) -> JSONValue {
        switch value {
        case .array(let items):
            return .array(items.map(decoded))
        case .object(let members):
            if let key = collision(members), let member = members[key] {
                if key.isExactly(name), let text = member.stringValue, let number = JSONNumber(exactNumber: text) {
                    return .number(number)
                } else if key.startsExactly(with: escape) {
                    return .object(JSONObject([(key.dropping(prefix: escape), decoded(member))]))
                }
            }
            return .object(JSONObject(members.map { ($0.key, decoded($0.value)) }))
        default:
            return value
        }
    }

    /// An entity or relationship with `each` done to its `data`; anything else as it is.
    private static func item(_ item: JSONValue, _ each: (JSONValue) -> JSONValue) -> JSONValue {
        guard case .object(var members) = item, let data = members.object("data") else { return item }
        members["data"] = .object(fields(data, each))
        return .object(members)
    }

    /// `each` of the values of `members`, never `members` itself: an item's data and the metadata aren't forms.
    private static func fields(_ members: JSONObject, _ each: (JSONValue) -> JSONValue) -> JSONObject {
        JSONObject(members.map { ($0.key, each($0.value)) })
    }

    private static func value(_ value: JSONValue) -> JSONValue {
        switch value {
        case .number(let number):
            guard let text = number.exactNumberText else { return value }
            return .object([name: .string(text)])
        case .array(let items):
            return .array(items.map(self.value))
        case .object(let members):
            if let key = collision(members), let member = members[key] {
                return .object(JSONObject([(escape + key, self.value(member))]))
            }
            return .object(fields(members, self.value))
        default:
            return value
        }
    }

    /// The key of `members` when it is a one-key object whose key is `exactNumber` after any `~`, compared by code
    /// unit; else nil.
    private static func collision(_ members: JSONObject) -> String? {
        guard members.count == 1, let key = members.keys.first else { return nil }
        let unescaped = key.utf8.drop { $0 == UInt8(ascii: "~") }
        return unescaped.elementsEqual(name.utf8) ? key : nil
    }
}
