import ProjectionsExtractor

/// A case's result with each `{"native": [type, text]}` in its free-form data the number a Swift extractor holds,
/// encoded as such (an `Int64`, a `UInt64`, a `Double`, an `Int128` or `UInt128` for a wider integer, or `json`, as
/// `JSONValue.parse` reads a document), each `{"record": fields}` a record of those fields, encoded through the keyed
/// and unkeyed containers a `Codable` struct encodes with, each `{"replayed": [path, model]}` the value the generation
/// store holds for that path and a basis of that model alone, and each `{"input": name}` that input as
/// `Request.inputs` reads it.
func native(_ request: Request, _ result: JSONObject) throws -> JSONObject {
    let store = Generations.read(from: request)
    func walk(_ value: JSONValue) throws -> JSONValue {
        switch value {
        case .array(let items):
            return .array(try items.map(walk))
        case .object(let members):
            if let (marker, given) = only(members), let resolved = try resolve(marker, given) {
                return resolved
            }
            return .object(JSONObject(try members.map { ($0.key, try walk($0.value)) }))
        default:
            return value
        }
    }
    func resolve(_ marker: String, _ given: JSONValue) throws -> JSONValue? {
        switch (marker, given) {
        case ("native", .array(let parts)):
            return try JSONValue(
                encoding: try nativeNumber(parts.first?.stringValue ?? "", parts.last?.stringValue ?? ""))
        case ("record", .object(let fields)):
            return try JSONValue(encoding: try record(fields))
        case ("replayed", .array(let parts)):
            let path = parts.first?.stringValue ?? ""
            let basis = try Basis([Basis.model: parts.last?.stringValue ?? ""])
            return try store.generate(path: path, basis: basis) {
                throw DriverError("the generation store holds no value for \(path)")
            }
        case ("input", .string(let name)):
            return request.inputs[name] ?? .null
        default:
            return nil
        }
    }
    /// A record's fields as it holds them: each native number its Swift type, each object a nested record.
    func record(_ fields: JSONObject) throws -> Native {
        .record(try fields.map { ($0.key, try held($0.value)) })
    }
    func held(_ value: JSONValue) throws -> Native {
        switch value {
        case .array(let items):
            return .list(try items.map(held))
        case .object(let members):
            if let (marker, given) = only(members) {
                if marker == "native", case .array(let parts) = given {
                    return try nativeNumber(parts.first?.stringValue ?? "", parts.last?.stringValue ?? "")
                } else if marker == "record", case .object(let fields) = given {
                    return try record(fields)
                } else if let resolved = try resolve(marker, given) {
                    return .json(resolved)
                }
            }
            return try record(members)
        default:
            return .json(value)
        }
    }
    func data(_ item: JSONValue) throws -> JSONValue {
        guard case .object(var members) = item, let data = members.object("data") else { return item }
        members["data"] = .object(JSONObject(try data.map { ($0.key, try walk($0.value)) }))
        return .object(members)
    }
    var built = result
    for listed in ["entities", "relationships"] {
        if let items = result.array(listed) {
            built[listed] = .array(try items.map(data))
        } else if let items = result.object(listed) {
            built[listed] = .object(JSONObject(try items.map { ($0.key, try data($0.value)) }))
        }
    }
    if let metadata = result.object("metadata") {
        built["metadata"] = .object(JSONObject(try metadata.map { ($0.key, try walk($0.value)) }))
    }
    return built
}

/// The one member of `members`, when it has exactly one: a marker, perhaps.
func only(_ members: JSONObject) -> (String, JSONValue)? {
    guard members.count == 1, let name = members.keys.first, let value = members[name] else { return nil }
    return (name, value)
}

/// A value as a Swift extractor holds it: a number of its own Swift type, a record of fields or a list, encoded through
/// the container a `Codable` type of that shape uses, each number by the container's method for its type.
indirect enum Native: Encodable {
    case int64(Int64)
    case uint64(UInt64)
    case double(Double)
    case int128(Int128)
    case uint128(UInt128)
    case json(JSONValue)
    case record([(String, Native)])
    case list([Native])

    struct Key: CodingKey {
        let stringValue: String
        var intValue: Int? { nil }

        init(stringValue: String) {
            self.stringValue = stringValue
        }

        init?(intValue: Int) {
            nil
        }
    }

    func encode(to encoder: any Encoder) throws {
        switch self {
        case .record(let fields):
            var container = encoder.container(keyedBy: Key.self)
            for (name, field) in fields {
                try field.encode(in: &container, forKey: Key(stringValue: name))
            }
        case .list(let items):
            var container = encoder.unkeyedContainer()
            for item in items {
                try item.encode(in: &container)
            }
        case .int64(let value): try encode(value, to: encoder)
        case .uint64(let value): try encode(value, to: encoder)
        case .double(let value): try encode(value, to: encoder)
        case .int128(let value): try encode(value, to: encoder)
        case .uint128(let value): try encode(value, to: encoder)
        case .json(let value): try encode(value, to: encoder)
        }
    }

    private func encode(_ value: some Encodable, to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }

    private func encode(in container: inout KeyedEncodingContainer<Key>, forKey key: Key) throws {
        switch self {
        case .int64(let value): try container.encode(value, forKey: key)
        case .uint64(let value): try container.encode(value, forKey: key)
        case .double(let value): try container.encode(value, forKey: key)
        case .int128(let value): try container.encode(value, forKey: key)
        case .uint128(let value): try container.encode(value, forKey: key)
        case .json(let value): try container.encode(value, forKey: key)
        case .record, .list: try container.encode(self, forKey: key)
        }
    }

    private func encode(in container: inout any UnkeyedEncodingContainer) throws {
        switch self {
        case .int64(let value): try container.encode(value)
        case .uint64(let value): try container.encode(value)
        case .double(let value): try container.encode(value)
        case .int128(let value): try container.encode(value)
        case .uint128(let value): try container.encode(value)
        case .json(let value): try container.encode(value)
        case .record, .list: try container.encode(self)
        }
    }
}

/// A case's native number: `type` (`int64`, `uint64`, `double`, `integer` or `json`) read from `text`.
func nativeNumber(_ type: String, _ text: String) throws -> Native {
    switch type {
    case "int64":
        return .int64(try parsed(Int64(text), text))
    case "uint64":
        return .uint64(try parsed(UInt64(text), text))
    case "double":
        return .double(try parsed(Double(text), text))
    case "integer":
        // Swift's widest integers are 128 bits, which every case's fits.
        if let signed = Int128(text) {
            return .int128(signed)
        }
        return .uint128(try parsed(UInt128(text), text))
    case "json":
        return .json(try JSONValue.parse(text))
    default:
        throw DriverError("no native type \(type)")
    }
}

/// `value`, `text` read as a number, or an error saying it isn't one.
func parsed<T>(_ value: T?, _ text: String) throws -> T {
    guard let value else { throw DriverError("not a number: \(text)") }
    return value
}
