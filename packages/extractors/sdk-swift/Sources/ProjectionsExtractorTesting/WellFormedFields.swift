import ProjectionsExtractor

// The extraction's own fields and its items' evidence, as ``WellFormed`` checks them.
extension WellFormed {
    /// The extraction's missing inputs and the shape of its presence, which the Engine reads before its items.
    static func inputsAndPresence(_ document: JSONObject) throws {
        if let missing = document["missingInputs"], !missingInputs(missing) {
            throw malformed(
                "/missingInputs must be at most \(maxMissingInputs) distinct nonblank paths, each of at most "
                    + "\(maxMissingInputChars) characters without NULs")
        } else if let presence = document["presence"], presence != "present", presence != "absent" {
            throw malformed("/presence must be present or absent")
        }
    }

    /// The most missing inputs an extraction names, as the Engine bounds them.
    static let maxMissingInputs = 256

    /// The longest missing input, in Unicode scalars, as the Engine bounds one.
    static let maxMissingInputChars = 1024

    private static func missingInputs(_ value: JSONValue) -> Bool {
        guard uniqueTexts(value), let paths = value.arrayValue, paths.count <= maxMissingInputs else { return false }
        return paths.compactMap(\.stringValue).allSatisfy { path in
            path.unicodeScalars.count <= maxMissingInputChars && !path.unicodeScalars.contains("\u{0}")
        }
    }

    /// Whether the extraction's presence agrees with its items and missing inputs, which the Engine checks after its
    /// items.
    static func presence(_ document: JSONObject) throws {
        let items = (document.array("entities") ?? []).count + (document.array("relationships") ?? []).count
        if document["presence"] == "absent", items > 0 || (document.array("missingInputs") ?? []).isEmpty {
            throw malformed("an absent extraction has no items, and names what is missing in /missingInputs")
        }
    }

    static func evidence(_ value: JSONValue, _ at: String) throws {
        guard let evidence = value.arrayValue else { throw malformed("\(at) must be an array") }
        for (index, each) in evidence.enumerated() {
            let whereAt = "\(at)/\(index)"
            guard let fields = each.objectValue, Set(fields.keys).isSubset(of: ["kind", "source", "location"]),
                text(fields["kind"]), text(fields["source"])
            else {
                throw malformed(
                    "\(whereAt) must be an object with a kind and a source, and nothing else but a location")
            }
            guard let location = fields["location"] else { continue }
            guard let place = location.objectValue, Set(place.keys).isSubset(of: ["line", "column"]),
                position(place["line"]), place["column"] == nil || position(place["column"])
            else {
                throw malformed("\(whereAt)/location must be an object with a line, and a column, from 1")
            }
        }
    }
}
