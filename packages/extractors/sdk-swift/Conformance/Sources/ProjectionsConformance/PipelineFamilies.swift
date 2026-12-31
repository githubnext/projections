import ProjectionsExtractor

/// A stage that records its name in the run's context; one named `fails` fails.
func recording(_ name: String) -> Stage<[String]> {
    Stage(name) { ran in
        if name == "fails" {
            throw DriverError("the stage `fails` ran")
        }
        ran.append(name)
    }
}

/// A composition case: its stages composed by its operations; the stages' names, or with `run`, the names the run
/// recorded.
func composition(_ testCase: JSONObject) throws -> JSONValue {
    let names = { (value: JSONValue?) in value?.arrayValue?.compactMap(\.stringValue) ?? [] }
    var pipeline = try Pipeline(names(testCase["stages"]).map(recording))
    for operation in (testCase.array("operations") ?? []).compactMap(\.arrayValue) {
        let name = operation[1].stringValue ?? ""
        switch operation[0].stringValue {
        case "before"?: pipeline = try pipeline.before(name, names(operation[2]).map(recording))
        case "after"?: pipeline = try pipeline.after(name, names(operation[2]).map(recording))
        case "replace"?: pipeline = try pipeline.replacing(name, with: recording(operation[2].stringValue ?? ""))
        case "without"?: pipeline = try pipeline.without(name)
        case let kind: throw DriverError("No composition operation \(kind ?? "")")
        }
    }
    guard testCase["run"] == true else {
        return .array(pipeline.names.map(JSONValue.string))
    }
    var ran: [String] = []
    try pipeline.run(&ran)
    return .array(ran.map(JSONValue.string))
}
