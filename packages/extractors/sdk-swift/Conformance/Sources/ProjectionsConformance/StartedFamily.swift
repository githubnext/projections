import Foundation
import ProjectionsExtractor

/// The argument that runs this driver as a started case's extractor.
let startedArgument = "--started"

/// A started case: an extractor run as a process of its own, as ``Extractor/run(summaries:_:)`` runs one, with the
/// runner's ``Launch/reportStarted`` when the case reports, that runs each of the case's tools with the SDK's tool
/// runner and then writes an extraction with no items; the first tool that fails fails it. Its answer is its exit
/// status and the document it wrote.
func started(_ testCase: JSONObject) throws -> JSONValue {
    let process = Process()
    process.executableURL = Bundle.main.executableURL ?? URL(fileURLWithPath: CommandLine.arguments[0])
    process.arguments = [startedArgument]
    var environment = ProcessInfo.processInfo.environment
    environment[caseVariable] = JSONValue.object(testCase).json
    environment[Launch.reportStarted] = testCase["report"]?.boolValue == true ? "1" : nil
    process.environment = environment
    let input = Pipe()
    let output = Pipe()
    process.standardInput = input
    process.standardOutput = output
    try process.run()
    try input.fileHandleForWriting.write(contentsOf: Data((testCase["stdin"] ?? .null).json.utf8))
    try input.fileHandleForWriting.close()
    let stdout = output.fileHandleForReading.readDataToEndOfFile()
    process.waitUntilExit()
    return [
        "exit": .number(JSONNumber(Int(process.terminationStatus))),
        "document": try JSONValue.parse(stdout),
    ]
}

/// A started case's extractor, run as this process: it runs each tool in the project's directory, with no trust check,
/// given its purpose when it has one, then writes an extraction with no items, and exits with its status.
func starting() throws -> Never {
    let testCase =
        try JSONValue.parse(ProcessInfo.processInfo.environment[caseVariable] ?? "").objectValue ?? JSONObject()
    let tools = (testCase.array("tools") ?? []).compactMap(\.objectValue)
    Extractor.run { request in
        for tool in tools {
            let command = tool.array("command")?.compactMap(\.stringValue) ?? []
            guard let program = command.first else {
                throw DriverError("a tool without a command")
            }
            let run = ToolCommand(program, Array(command.dropFirst()), purpose: tool.string("purpose"))
            _ = try request.run(run, requireTrust: false)
        }
        return Extraction()
    }
}
