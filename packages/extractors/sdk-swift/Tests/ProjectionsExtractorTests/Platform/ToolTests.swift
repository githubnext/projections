#if !os(Windows)
    import Foundation
    import Testing

    @testable import ProjectionsExtractor

    @Suite(.watched) struct ToolTests {
        let request: Request

        init() throws {
            request = try Request(
                data: ProjectionsExtractorTests.request(root: FileManager.default.temporaryDirectory.path))
        }

        @Test func runsATool() throws {
            let output = try request.run(
                ToolCommand("sh", ["-c", "printf out; printf err >&2"], standardInput: Data("in".utf8)))
            #expect(output.standardOutput == "out")
            #expect(output.standardError == "err")
        }

        @Test func runsAToolNamedByAPathRelativeToItsWorkingDirectory() throws {
            let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            defer { try? FileManager.default.removeItem(at: directory) }
            // A link to a tool, not a script written here: one being written can't run while a tool another test
            // starts holds it open (ETXTBSY). Named as its target is, which a multi-call coreutils reads.
            try FileManager.default.createSymbolicLink(
                atPath: directory.appendingPathComponent("echo").path, withDestinationPath: "/bin/echo")
            let output = try request.run(ToolCommand("./echo", ["here"], workingDirectory: directory.path))
            #expect(output.standardOutput == "here\n")
        }

        @Test func findsAToolWhoseNameHasASeparatorAsAPath() {
            let found = ToolPath.resolved("a/\u{301}b", environment: ["PATH": "/bin"], directory: "/work")
            #expect(found == "/work/a/\u{301}b")
        }

        @Test func saysHowAToolEndedAndNeverWhatItWasGiven() {
            #expect {
                try request.run(ToolCommand("sh", ["-c", "echo s3cr3t >&2; exit 3"], purpose: "Reading\n  it"))
            } throws: { error in
                let summary = Failures.summary(of: error, .sdk)
                return summary == "Reading it failed: sh exited with exit code 3" && "\(error)".contains("s3cr3t")
            }
            #expect {
                try request.run(ToolCommand("sh", ["-c", "kill -s KILL $$"]))
            } throws: { error in
                (error as? ToolError)?.reason == .stopped(signal: "SIGKILL")
            }
            #expect {
                try request.run(ToolCommand("no-such-tool-anywhere"))
            } throws: { error in
                (error as? ToolError)?.reason == .notStarted
            }
        }

        @Test func saysAFailedToolsPurposeThenHowItEndedAsTheCatalogsWords() throws {
            let tooLarge: JSONObject = [
                "tool": "sh", "setting": "maxStandardOutput", "over": "command", "written": 3, "limit": 2,
                "extraction": .number(JSONNumber(Contract.defaultStdout)),
                "most": .number(JSONNumber(Contract.maxStdout)),
            ]
            let cases: [(ToolCommand, JSONValue)] = [
                (
                    ToolCommand("sh", ["-c", "exit 3"], purpose: "Reading\n  it"),
                    [
                        ["id": "sdk.purpose-failed", "args": ["purpose": "Reading it"]],
                        ["id": "sdk.tool-exited", "args": ["tool": "sh", "code": 3]],
                    ]
                ),
                (
                    ToolCommand("no-such-tool-anywhere"),
                    [["id": "sdk.tool-not-started", "args": ["tool": "no-such-tool-anywhere"]]]
                ),
                (
                    ToolCommand("sh", ["-c", "kill -s KILL $$"]),
                    [["id": "sdk.tool-stopped", "args": ["tool": "sh", "by": "name", "signal": "SIGKILL"]]]
                ),
                (
                    ToolCommand("sh", ["-c", "printf abc"], maxStandardOutput: 2),
                    [["id": "sdk.tool-output-too-large", "args": .object(tooLarge)]]
                ),
            ]
            for (command, words) in cases {
                let error = try #require(throws: ToolError.self) { try request.run(command) }
                #expect(Failures.summarized(error, .sdk).words.map { .array($0.map(\.json)) } == words)
            }
            let numbered = ToolError(tool: "sh", reason: .stopped(signal: "signal 42"))
            #expect(Failures.summary(of: numbered, .sdk) == "sh was stopped by signal 42")
            #expect(
                FailureWords.tool(numbered)?.json
                    == ["id": "sdk.tool-stopped", "args": ["tool": "sh", "by": "number", "signal": 42]])
        }

        @Test func runsToolsAtOnceFromConcurrentTasks() async throws {
            // More at once than macOS gives Swift concurrency threads: each blocks one while its pipes drain.
            let request = request
            let outputs = try await withThrowingTaskGroup(of: String.self) { group in
                for index in 0..<16 {
                    group.addTask { try request.run(ToolCommand("sh", ["-c", "printf \(index)"])).standardOutput }
                }
                return try await group.reduce(into: Set<String>()) { $0.insert($1) }
            }
            #expect(outputs == Set((0..<16).map(String.init)))
        }

        @Test func boundsWhatAToolWrites() {
            #expect {
                try request.run(ToolCommand("sh", ["-c", "printf abc"], maxStandardOutput: 2))
            } throws: { error in
                (error as? ToolError)?.reason
                    == .outputTooLarge(limit: 2, written: 3, extractionLimit: Contract.defaultStdout)
                    && (error as? ToolError)?.standardOutput == Data("ab".utf8)
            }
        }

        @Test func keepsTheEndOfStderrFromALineStart() {
            let text = ToolRunner.end("first line\nsecond line\nthird", 12)
            #expect(text == Limits.omitted + "third")
        }

        @Test func recordsALaunchWithHowItEndedAndReportsItOnlyWhenAsked() throws {
            // Found by purpose: other tests start programs at the same time.
            let purpose = "Exiting \(UUID().uuidString)"
            _ = try? request.run(ToolCommand("sh", ["-c", "exit 3"], purpose: purpose))
            let missing = "Missing \(UUID().uuidString)"
            _ = try? request.run(ToolCommand("no-such-tool-anywhere", purpose: missing))
            let exited = try #require(Launch.started.last { $0.purpose == purpose })
            #expect(exited.program == "/bin/sh" || exited.program.hasSuffix("/sh"))
            #expect(exited.outcome == .exited && exited.exitCode == 3 && exited.reason == nil)
            let notStarted = try #require(Launch.started.last { $0.purpose == missing })
            #expect(notStarted.outcome == .notStarted && notStarted.reason != nil)

            let document = Data("{\"protocolVersion\":0}".utf8)
            #expect(Launch.reported(in: document, reporting: false) == document)
            for written in [document, Data("{}".utf8)] {
                let reported = try JSONValue.parse(Launch.reported(in: written, reporting: true)).objectValue
                let starts = reported?.array("started")?.compactMap(\.objectValue) ?? []
                #expect(starts.contains { $0.string("purpose") == purpose && $0.string("outcome") == "exited" })
            }
        }

        @Test func refusesAnUntrustedRun() throws {
            var json = try JSONValue.parse(ProjectionsExtractorTests.request()).objectValue ?? [:]
            json["capabilities"] = ["trusted": false, "network": false]
            let untrusted = try Request(json: JSONValue.object(json).json)
            #expect(throws: ProtocolError.self) { try untrusted.run("true") }
        }
    }
#endif
