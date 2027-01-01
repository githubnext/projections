import Foundation

/// A program started for a purpose, recorded. The Swift SDK starts programs through one recorded place, so a run lists
/// what that code started: ``start(_:_:directory:environment:purpose:configure:)``, the only place it makes a
/// `Process`. The tool runner (``Request/run(_:requireTrust:)``) and the SDK's own
/// Git start their programs through it, and it records each (``started``). When the runner asks (``reportStarted``),
/// the extractor reports the record beside its extraction or failure report as `started`
/// (docs/contracts/extractor-started.md), which the runner adds to its own. The record is an audit trail of that code,
/// not a guarantee: what those programs start, and what third-party libraries start internally, is invisible to it.
///
/// Run a tool with ``Request/run(_:requireTrust:)``: it checks trust, gives the tool its environment and bounds its
/// output. Use ``start(_:_:directory:environment:purpose:configure:)`` itself only for what that can't run, such as a
/// program the extractor speaks to while it runs:
///
/// ```swift
/// let input = Pipe()
/// let output = Pipe()
/// let server = try Launch.start(program, ["--stdio"], purpose: "Reading the schema from its server") { process in
///     process.standardInput = input
///     process.standardOutput = output
/// }
/// // ... speak to it ...
/// server.wait()
/// ```
public final class Launch: @unchecked Sendable {
    /// The variable the runner sets, to `1`, when it reads `started` beside the extraction or failure report: without
    /// it, an extractor reports nothing, as a runner that doesn't read the name would reject it.
    public static let reportStarted = "PROJECTIONS_REPORT_STARTED"

    /// The most starts one extraction reports: the latest, as a run's log keeps the latest.
    public static let maxStarted = 100

    /// The most characters (Unicode scalars) of a start's program, purpose, directory or reason reported, so a report
    /// stays small.
    static let maxFieldCharacters = 512

    /// Why the SDK starts Git, as the record of the programs it started says it.
    static let gitPurpose = "Reading the revision with Git"

    /// How a start went, as far as the code that started it saw.
    public enum Outcome: String, Hashable, Sendable {
        /// Started, and not seen to end.
        case running
        /// Exited with its ``Started/exitCode``.
        case exited
        /// Ended without an exit code, by a signal, for its ``Started/reason``.
        case ended
        /// Couldn't start, for its ``Started/reason``.
        case notStarted = "not-started"
        /// Stopped by the code that started it (it wrote too much, or wasn't needed any more).
        case stopped
    }

    /// One program started, as the protocol's `started` carries it.
    public struct Started: Hashable, Sendable {
        /// The program as started: the file found for it, when the SDK found it.
        public let program: String
        /// Why it started, in the words of the code that started it; nil for none.
        public let purpose: String?
        /// The absolute directory it ran in.
        public let directory: String
        /// How it went.
        public internal(set) var outcome: Outcome
        /// Its exit code, when it ``Outcome/exited``.
        public internal(set) var exitCode: Int32?
        /// Why it ``Outcome/ended`` or ``Outcome/notStarted``; else nil.
        public internal(set) var reason: String?

        /// Its JSON: `{"program", "purpose"?, "directory", "outcome", "exitCode"?, "reason"?}`.
        public var json: JSONObject {
            var json: JSONObject = ["program": .string(program)]
            if let purpose {
                json["purpose"] = .string(purpose)
            }
            json["directory"] = .string(directory)
            json["outcome"] = .string(outcome.rawValue)
            if let exitCode {
                json["exitCode"] = .number(JSONNumber(Int(exitCode)))
            }
            if let reason {
                json["reason"] = .string(reason)
            }
            return json
        }
    }

    /// The process, started.
    public let process: Process
    private let entry: Entry
    private let exit: ProcessExit

    private init(_ process: Process, _ entry: Entry, _ exit: ProcessExit) {
        self.process = process
        self.entry = entry
        self.exit = exit
    }

    /// Starts `program` with `arguments`, as `Process.run()` does, for `purpose`, recorded as started: the program as
    /// given (find it first, the way your code finds it), in `directory`, this process's when nil, with exactly
    /// `environment`, this process's when nil. `configure` sets the rest of the process before it starts, such as its
    /// standard input, output and error; a `terminationHandler` it sets still runs, and its end is recorded when it
    /// comes. A program that doesn't start is recorded with why, and its error thrown.
    ///
    /// - Parameters:
    ///   - program: The path of the program to run.
    ///   - arguments: Its arguments, without the program.
    ///   - directory: The directory it runs in; nil for this process's.
    ///   - environment: Its whole environment; nil for this process's.
    ///   - purpose: Why it starts, in a few words (as ``ToolCommand/purpose`` takes them); nil or blank for none.
    ///   - configure: Sets the rest of the process, not yet started.
    /// - Returns: The launch, to wait for it or stop it.
    /// - Throws: What `configure` throws, or the error `Process.run()` throws when it doesn't start.
    public static func start(
        _ program: String,
        _ arguments: [String] = [],
        directory: String? = nil,
        environment: [String: String]? = nil,
        purpose: String? = nil,
        configure: (Process) throws -> Void = { _ in }
    ) throws -> Launch {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: program)
        process.arguments = arguments
        if let directory {
            process.currentDirectoryURL = URL(fileURLWithPath: directory, isDirectory: true)
        }
        if let environment {
            process.environment = environment
        }
        try configure(process)
        let entry = record.add(program: program, purpose: purpose, directory: absolute(directory ?? ""))
        let earlier = process.terminationHandler
        let exit = ProcessExit(process) { ended in
            earlier?(ended)
            record.ended(entry, ended)
        }
        do {
            try process.run()
        } catch {
            record.update(entry, .notStarted, reason: error.localizedDescription)
            throw error
        }
        return Launch(process, entry, exit)
    }

    /// Waits until the process has ended, which the record says.
    public func wait() {
        exit.wait()
    }

    /// Records that the code that started it stopped it (it wrote too much, or wasn't needed any more): how it ends
    /// after this stays unsaid.
    public func stopped() {
        Launch.record.update(entry, .stopped)
    }

    /// Stops the process, recorded as stopped: ``stopped()``, then `Process.terminate()` when it is still running.
    public func stop() {
        stopped()
        if process.isRunning {
            process.terminate()
        }
    }

    /// The programs this process started, oldest first, as `started` carries them: at most ``maxStarted``, the latest.
    public static var started: [Started] {
        record.all
    }

    /// Whether the runner asked for `started`: ``reportStarted`` is `1`.
    public static var reporting: Bool {
        ProcessInfo.processInfo.environment[reportStarted] == "1"
    }

    /// Records that `program`, for `purpose` in `directory`, couldn't start, for `reason`: refused by a lookup of the
    /// SDK's own before it reached ``start(_:_:directory:environment:purpose:configure:)``.
    static func notStarted(_ program: String, purpose: String?, directory: String, reason: String) {
        let entry = record.add(program: program, purpose: purpose, directory: absolute(directory))
        record.update(entry, .notStarted, reason: reason)
    }

    /// `document`, an extraction or a failure report written as a JSON object, with `started` when `reporting` and there
    /// is any; otherwise as it is, as a runner that doesn't ask would reject the name.
    static func reported(in document: Data, reporting: Bool = Launch.reporting) -> Data {
        let starts = started
        guard reporting, !starts.isEmpty, document.last == UInt8(ascii: "}") else { return document }
        let body = document.dropLast()
        let whitespace: Set<UInt8> = [0x20, 0x09, 0x0A, 0x0D]
        let empty = body.last(where: { !whitespace.contains($0) }) == UInt8(ascii: "{")
        let list = JSONValue.array(starts.map { .object($0.json) }).json
        return body + Data(((empty ? "" : ",") + "\"started\":" + list + "}").utf8)
    }

    /// `directory`, resolved against this process's directory when relative; this process's when empty. Never
    /// standardized, which on macOS would drop a `/private` the runner's paths keep.
    private static func absolute(_ directory: String) -> String {
        let here = FileManager.default.currentDirectoryPath
        if directory.isEmpty {
            return here
        } else if (directory as NSString).isAbsolutePath {
            return directory
        } else {
            return (here as NSString).appendingPathComponent(directory)
        }
    }

    /// `text`, cut to ``maxFieldCharacters`` Unicode scalars with an ellipsis.
    static func cut(_ text: String) -> String {
        let scalars = text.unicodeScalars
        guard scalars.count > maxFieldCharacters else { return text }
        return String(String.UnicodeScalarView(scalars.prefix(maxFieldCharacters))) + "\u{2026}"
    }

    private static let record = Record()

    /// A start in the record, whose outcome its launch may change; guarded by its ``Record``'s lock.
    private final class Entry: @unchecked Sendable {
        var started: Started
        var stopped = false

        init(_ started: Started) {
            self.started = started
        }
    }

    /// The latest ``maxStarted`` starts, oldest first.
    private final class Record: @unchecked Sendable {
        private let lock = NSLock()
        private var entries: [Entry] = []

        var all: [Started] {
            lock.withLock { entries.map(\.started) }
        }

        func add(program: String, purpose: String?, directory: String) -> Entry {
            let spoken = (purpose ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            let entry = Entry(
                Started(
                    program: Launch.cut(program), purpose: spoken.isEmpty ? nil : Launch.cut(spoken),
                    directory: Launch.cut(directory), outcome: .running))
            lock.withLock {
                entries.append(entry)
                if entries.count > Launch.maxStarted {
                    entries.removeFirst(entries.count - Launch.maxStarted)
                }
            }
            return entry
        }

        /// Records `outcome` for `entry`; an end only when the code that started it hasn't stopped it (`ending`).
        func update(
            _ entry: Entry, _ outcome: Outcome, exitCode: Int32? = nil, reason: String? = nil, ending: Bool = false
        ) {
            lock.withLock {
                guard !(ending && entry.stopped) else { return }
                entry.stopped = entry.stopped || outcome == .stopped
                entry.started.outcome = outcome
                entry.started.exitCode = exitCode
                entry.started.reason = reason.map(Launch.cut)
            }
        }

        /// Records how `process` ended, unless the code that started it stopped it.
        func ended(_ entry: Entry, _ process: Process) {
            switch process.terminationReason {
            case .exit:
                update(entry, .exited, exitCode: process.terminationStatus, ending: true)
            case .uncaughtSignal:
                update(entry, .ended, reason: "ended by signal \(process.terminationStatus)", ending: true)
            @unknown default:
                update(entry, .ended, reason: "ended", ending: true)
            }
        }
    }
}
