import ProjectionsExtractor

/// The guarantee whose value is `value`, as the stage `spec` gives or needs it: checked when the stage's `checks` name
/// the stage whose having run makes it hold.
func guarantee(_ spec: JSONValue, _ value: String) throws -> Guarantee<[String]> {
    guard let range = value.range(of: "/guarantee/") else {
        throw DriverError("\(value) isn't a guarantee's value")
    }
    let made = try Guarantee<[String]>(
        validating: String(value[..<range.lowerBound]), String(value[range.upperBound...]))
    guard let stage = spec.objectValue?.object("checks")?[value]?.stringValue else {
        return made
    }
    return made.checked { ran in ran.contains(stage) }
}

/// A guarantees case's stage: a name, or `{name, gives, needs, checks}`, which records its name in the run's context;
/// one named `fails` fails.
func declared(_ spec: JSONValue) throws -> Stage<[String]> {
    var stage = recording(spec.stringValue ?? spec.objectValue?.string("name") ?? "")
    for value in (spec.objectValue?.array("gives") ?? []).compactMap(\.stringValue) {
        stage = stage.gives(try guarantee(spec, value))
    }
    for value in (spec.objectValue?.array("needs") ?? []).compactMap(\.stringValue) {
        stage = stage.needs(try guarantee(spec, value))
    }
    return stage
}

/// A guarantees case: a guarantee's value, or a pipeline whose stages need and give guarantees, composed, then checked
/// or run as a composition case is.
func guarantees(_ testCase: JSONObject) throws -> JSONValue {
    if let parts = testCase.array("guarantee") {
        let part = { (at: Int) in parts[at].stringValue ?? "" }
        return .string(try Guarantee<[String]>(validating: part(0), part(1)).value)
    }
    let stages = { (value: JSONValue?) in try (value?.arrayValue ?? []).map(declared) }
    var pipeline = try Pipeline(try stages(testCase["stages"]))
    for operation in (testCase.array("operations") ?? []).compactMap(\.arrayValue) {
        let name = operation[1].stringValue ?? ""
        switch operation[0].stringValue {
        case "before"?: pipeline = try pipeline.before(name, try stages(operation[2]))
        case "after"?: pipeline = try pipeline.after(name, try stages(operation[2]))
        case "replace"?: pipeline = try pipeline.replacing(name, with: try declared(operation[2]))
        case "without"?: pipeline = try pipeline.without(name)
        case let kind: throw DriverError("No composition operation \(kind ?? "")")
        }
    }
    guard testCase["run"] == true else {
        try pipeline.check()
        return .array(pipeline.names.map(JSONValue.string))
    }
    var ran: [String] = []
    try pipeline.run(&ran)
    return .array(ran.map(JSONValue.string))
}
