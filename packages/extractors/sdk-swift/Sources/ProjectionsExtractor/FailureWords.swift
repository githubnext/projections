/// One message of a failure's words: a failure's summary as messages of the extractor SDKs' English catalog
/// (.decisions/0119-producer-words-are-a-catalog-beside-it.md), each an ID of packages/extractors/sdk/messages/en.json
/// and its arguments, which every SDK emits alike for the same failure, beside the summary's English, which this SDK
/// writes as it always has: it formats no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md).
struct FailureWord: Hashable, Sendable {
    /// The message's ID in the SDKs' catalog (`sdk.tool-exited`).
    let id: String
    /// Its arguments, each text or a whole number (an exit code, a byte count), never text a number is written in.
    let args: JSONObject

    init(_ id: String, _ args: JSONObject = [:]) {
        self.id = id
        self.args = args
    }

    /// The message as a failure report's `words` hold it.
    var json: JSONValue {
        ["id": .string(id), "args": .object(args)]
    }
}

/// The messages of the SDKs' catalog a failure's summary in the SDK's words says, and how it says them.
enum FailureWords {
    /// An extractor that ended with an error the SDK has no other words for.
    static let extractorFailed = "sdk.extractor-failed"
    /// ``extractorFailed``, with the error's type (`type`).
    static let extractorFailedWithType = "sdk.extractor-failed-with-type"
    /// What the extractor was doing when a tool ``Request/run(_:requireTrust:)`` ran failed, in its author's words
    /// (`purpose`).
    static let purposeFailed = "sdk.purpose-failed"
    /// A stage of a ``Pipeline`` that failed (`stage`, its name quoted as the summary quotes it).
    static let stageFailed = "sdk.composition-stage-failed"
    /// ``stageFailed``, with the error's type (`type`).
    static let stageFailedWithType = "sdk.composition-stage-failed-with-type"
    /// A tool that didn't start.
    static let toolNotStarted = "sdk.tool-not-started"
    /// A tool that exited with an exit code other than 0.
    static let toolExited = "sdk.tool-exited"
    /// A tool a signal stopped: `by` says whether by its name or its number.
    static let toolStopped = "sdk.tool-stopped"
    /// A tool that wrote more to stdout than it was allowed: `over` says which limit, and `setting` which setting
    /// raises it.
    static let toolOutputTooLarge = "sdk.tool-output-too-large"

    /// The setting of a command that bounds its stdout below the extraction's limit, as this SDK names it
    /// (``ToolCommand/maxStandardOutput``).
    static let outputSetting = "maxStandardOutput"
    /// What a signal the platform has no name for is said as, before its number (`signal 42`).
    static let numberedSignal = "signal "

    /// `parts` as a failure's words, for a summary whose whole text, before its bound, is `text`, each text argument
    /// bounded as a summary is (``Failures/bounded(_:)``): nil for no parts, more than ``Limits/maxFailureWords``, a
    /// part that has none (a summary partly in other words has none), or a summary its bound cuts, which they'd say
    /// more than.
    static func of(_ parts: [FailureWord?], text: String) -> [FailureWord]? {
        let words = parts.compactMap { $0 }
        guard !words.isEmpty, words.count == parts.count, words.count <= Limits.maxFailureWords,
            text.unicodeScalars.count <= Limits.maxSummaryCharacters
        else { return nil }
        return words.map { word in
            var args = JSONObject()
            for name in word.args.keys {
                let arg = word.args[name]
                args[name] = arg?.stringValue.map { .string(Failures.bounded($0)) } ?? arg
            }
            return FailureWord(word.id, args)
        }
    }

    /// What a failure's summary says when the tool it ran for `purpose` failed.
    static func purpose(_ purpose: String) -> FailureWord {
        FailureWord(purposeFailed, ["purpose": .string(purpose)])
    }

    /// What a failure's summary says of the stage `name` that failed, with the error's type `type` when it ends it.
    static func stage(_ name: String, type: String? = nil) -> FailureWord {
        let stage: JSONValue = .string("`\(name)`")
        guard let type else { return FailureWord(stageFailed, ["stage": stage]) }
        return FailureWord(stageFailedWithType, ["stage": stage, "type": .string(type)])
    }

    /// What a failure's summary says of an extractor that failed with an error of the type `type`, if it has a name.
    static func extractor(type: String?) -> FailureWord {
        guard let type else { return FailureWord(extractorFailed) }
        return FailureWord(extractorFailedWithType, ["type": .string(type)])
    }

    /// What a failure's summary says of `error` (``ToolError/summary``): nil for stdout that isn't UTF-8, which the
    /// summary says in words no message of the catalog has.
    static func tool(_ error: ToolError) -> FailureWord? {
        let tool: JSONValue = .string(error.tool)
        switch error.reason {
        case .notStarted:
            return FailureWord(toolNotStarted, ["tool": tool])
        case .exited(let code):
            return FailureWord(toolExited, ["tool": tool, "code": .number(JSONNumber(Int(code)))])
        case .stopped(let signal):
            return stopped(tool, signal)
        case .outputTooLarge(let limit, let written, let extractionLimit):
            return tooLarge(tool, limit: limit, written: written, extractionLimit: extractionLimit)
        case .outputNotUTF8:
            return nil
        }
    }

    /// A tool the signal `signal` stopped, by its name (`SIGKILL`), or by its number when the platform has no name for
    /// it (`signal 42`).
    private static func stopped(_ tool: JSONValue, _ signal: String) -> FailureWord? {
        guard signal.hasPrefix(numberedSignal) else {
            return FailureWord(toolStopped, ["tool": tool, "by": "name", "signal": .string(signal)])
        }
        guard let number = Int(signal.dropFirst(numberedSignal.count)) else { return nil }
        return FailureWord(toolStopped, ["tool": tool, "by": "number", "signal": .number(JSONNumber(number))])
    }

    /// A tool that wrote `written` bytes (nil past ``Contract/maxStdout``) over `limit`, its command's own when
    /// `extractionLimit`, the extraction's, is above it: which limit (`over`), as ``ToolError/tooLarge`` says it.
    private static func tooLarge(_ tool: JSONValue, limit: Int, written: Int?, extractionLimit: Int?) -> FailureWord {
        var args: JSONObject = [
            "tool": tool, "setting": .string(outputSetting), "most": .number(JSONNumber(Contract.maxStdout)),
        ]
        guard let written else {
            args["over"] = "most"
            return FailureWord(toolOutputTooLarge, args)
        }
        args["written"] = .number(JSONNumber(written))
        args["limit"] = .number(JSONNumber(limit))
        if let extractionLimit {
            args["over"] = written <= extractionLimit ? "command" : "command-and-extraction"
            args["extraction"] = .number(JSONNumber(extractionLimit))
        } else {
            args["over"] = "extraction"
        }
        return FailureWord(toolOutputTooLarge, args)
    }
}
