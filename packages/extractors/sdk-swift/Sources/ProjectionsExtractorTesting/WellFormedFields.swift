import ProjectionsExtractor

// The extraction's own fields and its items' evidence, as ``WellFormed`` checks them.
extension WellFormed {
    /// The extraction's optional fields, each of its shape.
    static func fields(_ document: JSONObject) throws {
        let objects = { (value: JSONValue) in value.arrayValue?.allSatisfy { $0.objectValue != nil } ?? false }
        if let vocabularies = document["vocabularies"], !uniqueTexts(vocabularies) {
            throw malformed("/vocabularies must be distinct vocabulary names")
        } else if let volatile = document["volatile"], !objects(volatile) {
            throw malformed("/volatile must be an array of objects")
        } else if let presentation = document["presentation"], !objects(presentation) {
            throw malformed("/presentation must be an array of objects")
        } else if let missing = document["missingInputs"], !uniqueTexts(missing) {
            throw malformed("/missingInputs must be distinct nonblank paths")
        } else if let metadata = document["metadata"], metadata.objectValue == nil {
            throw malformed("/metadata must be an object")
        }
        let presence = document["presence"]
        let items = (document.array("entities") ?? []).count + (document.array("relationships") ?? []).count
        if let presence, presence != "present", presence != "absent" {
            throw malformed("/presence must be present or absent")
        } else if presence == "absent", items > 0 || (document.array("missingInputs") ?? []).isEmpty {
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
