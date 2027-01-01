import Foundation

// Tools a request runs in the runner's supervision.
extension Request {
    /// The most a tool may write to stdout: what the extractor itself may write, the definition's
    /// `execution.maxOutputBytes` (``Contract/defaultStdout`` unless it says otherwise, never more than
    /// ``Contract/maxStdout``).
    public var maxToolOutput: Int {
        ToolEnvironment.maxOutput(definition)
    }

    /// The names of the environment variables the definition grants its tools (`execution.environment`).
    ///
    /// - Throws: ``ProtocolError`` when `execution.environment` isn't an array of strings.
    public var grantedVariables: [String] {
        get throws { try ToolEnvironment.granted(definition) }
    }

    /// Does nothing, as every run is trusted. Deprecated, and removed in 0.19.0.
    @available(
        *, deprecated,
        message:
            "Does nothing: every run is trusted, as Projections runs a repository's projections as a test runner runs its tests; removed in 0.19.0 (deprecations: swift-sdk-trust)"
    )
    public func requireTrust() throws {}

    /// The environment a tool runs with: the base one (a UTF-8 locale, UTC, and `PATH`, `SystemRoot`, the temporary
    /// directory and toolchain caches the runner gives the extractor, and on Windows its machine locations and user
    /// folder stand-ins) plus each of `names` this process has, all with this process's values.
    public func toolEnvironment(_ names: [String]) -> [String: String] {
        ToolEnvironment.of(names)
    }

    /// Runs `command` in the runner's supervision: in the project's directory unless it names another, with
    /// ``toolEnvironment(_:)`` of the ``grantedVariables`` and its own variables over them, and stdout bounded by
    /// ``maxToolOutput``.
    ///
    /// - Returns: Its stdout, and the end of its stderr.
    /// - Throws: ``ProtocolError`` when the definition's grants are malformed, and ``ToolError`` when the tool didn't
    ///   start, failed, wrote more than it may, or wrote stdout that isn't UTF-8.
    public func run(_ command: ToolCommand) throws -> ToolOutput {
        var environment = toolEnvironment(try grantedVariables)
        for (name, value) in command.environment {
            // Windows reads names in any case, so the command's own replaces an inherited `PATH` it names `Path`.
            if ToolPath.windows {
                for inherited in environment.keys where inherited.lowercased() == name.lowercased() {
                    environment[inherited] = nil
                }
            }
            environment[name] = value
        }
        let extraction = maxToolOutput
        // The command's own cap, when it is lower than the extraction's and so the limit the tool is held to.
        let capped = command.maxStandardOutput.map { $0 < extraction } ?? false
        do {
            return try ToolRunner.run(
                command.tool,
                command.arguments,
                directory: try command.workingDirectory ?? root,
                input: command.standardInput,
                environment: environment,
                limit: capped ? command.maxStandardOutput ?? extraction : extraction,
                extractionLimit: capped ? extraction : nil
            )
        } catch var error as ToolError {
            error.purpose = command.purposeLine
            throw error
        }
    }

    /// Runs `command` as ``run(_:)`` does, ignoring `requireTrust`, as every run is trusted. Deprecated, and removed in
    /// 0.19.0.
    @available(
        *, deprecated,
        message: "Ignored: every run is trusted; use run(_:); removed in 0.19.0 (deprecations: swift-sdk-trust)"
    )
    public func run(_ command: ToolCommand, requireTrust: Bool) throws -> ToolOutput {
        try run(command)
    }

    /// Runs `tool` with `arguments` as ``run(_:)`` does.
    @discardableResult
    public func run(_ tool: String, _ arguments: String...) throws -> ToolOutput {
        try run(ToolCommand(tool, arguments))
    }
}
