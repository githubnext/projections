import ProjectionsExtractor

/// A case's result with each `{"native": [type, text]}` in its free-form data the number a Swift extractor holds,
/// encoded as its record would encode it (an `Int64`, a `UInt64`, a `Double`, an `Int128` or `UInt128` for a wider
/// integer, or `json`, as `JSONValue.parse` reads a document), each `{"record": fields}` those fields (a record writes
/// its fields as an object), each `{"replayed": [path, model]}` the value the generation store holds for that path and a
/// basis of that model alone, and each `{"input": name}` that input as `Request.inputs` reads it.
func native(_ request: Request, _ result: JSONObject) throws -> JSONObject {
    let store = Generations.read(from: request)
    func walk(_ value: JSONValue) throws -> JSONValue {
        switch value {
        case .array(let items):
            return .array(try items.map(walk))
        case .object(let members):
            if members.count == 1, let marker = members.keys.first, let given = members[marker],
                let resolved = try resolve(marker, given)
            {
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
            return try nativeNumber(parts.first?.stringValue ?? "", parts.last?.stringValue ?? "")
        case ("record", .object):
            return try walk(given)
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

/// A case's native number: `type` (`int64`, `uint64`, `double`, `integer` or `json`) read from `text`, as its record
/// encodes it.
func nativeNumber(_ type: String, _ text: String) throws -> JSONValue {
    switch type {
    case "int64":
        return try JSONValue(encoding: try parsed(Int64(text), text))
    case "uint64":
        return try JSONValue(encoding: try parsed(UInt64(text), text))
    case "double":
        return try JSONValue(encoding: try parsed(Double(text), text))
    case "integer":
        // Swift's widest integers are 128 bits, which every case's fits.
        if let signed = Int128(text) {
            return try JSONValue(encoding: signed)
        }
        return try JSONValue(encoding: try parsed(UInt128(text), text))
    case "json":
        return try JSONValue.parse(text)
    default:
        throw DriverError("no native type \(type)")
    }
}

/// `value`, `text` read as a number, or an error saying it isn't one.
func parsed<T>(_ value: T?, _ text: String) throws -> T {
    guard let value else { throw DriverError("not a number: \(text)") }
    return value
}
