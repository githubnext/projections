import Foundation
import Testing

/// A test still running after ``Watchdog/limit`` ends the run, naming it and, on macOS, where the package's code in
/// every thread waits, rather than holding CI until the job times out with nothing said. Each is said as an issue
/// Swift Testing records, which `tools test` reads.
struct Watched: SuiteTrait, TestTrait, TestScoping {
    var isRecursive: Bool { true }

    func provideScope(
        for test: Test, testCase: Test.Case?, performing function: @Sendable () async throws -> Void
    ) async throws {
        guard !test.isSuite else {
            return try await function()
        }
        let location = test.sourceLocation
        let started = Watchdog.shared.started(
            "Test \(test.name) recorded an issue at \(location.fileName):\(location.line):\(location.column)")
        defer { Watchdog.shared.ended(started) }
        try await function()
    }
}

extension Trait where Self == Watched {
    /// Ends the run when one of the suite's tests hangs.
    static var watched: Watched { Watched() }
}

final class Watchdog: @unchecked Sendable {
    static let shared = Watchdog()

    /// How long a test may run: each takes well under a second, so this is a hang.
    static let limit: TimeInterval = 120

    private let lock = NSLock()
    private var running: [UUID: (name: String, since: Date)] = [:]

    private init() {
        let thread = Thread { [unowned self] in
            while true {
                Thread.sleep(forTimeInterval: 5)
                self.check()
            }
        }
        thread.name = "Watchdog"
        thread.start()
    }

    func started(_ name: String) -> UUID {
        let id = UUID()
        lock.withLock { running[id] = (name, Date()) }
        return id
    }

    func ended(_ id: UUID) {
        _ = lock.withLock { running.removeValue(forKey: id) }
    }

    private func check() {
        let now = Date()
        let tests = lock.withLock { running.values.map { ($0.name, now.timeIntervalSince($0.since)) } }
        guard tests.contains(where: { $0.1 > Watchdog.limit }) else {
            return
        }
        var said = Watchdog.waits().map {
            "✘ Test watchdog recorded an issue at \($0.at):1: a thread waits in \($0.in)"
        }
        said += tests.map { "✘ \($0.0): hung, running for \(Int($0.1)) s" }
        FileHandle.standardError.write(Data((said.joined(separator: "\n") + "\n").utf8))
        abort()
    }

    /// Where the package's code waits in each thread, by `sample`'s call graph on macOS: its frames that name a
    /// source line (`Tool.swift:97`) and the function there; none elsewhere.
    private static func waits() -> [(at: String, in: String)] {
        #if os(macOS)
            let file = FileManager.default.temporaryDirectory.appendingPathComponent("watchdog-\(UUID().uuidString)")
            defer { try? FileManager.default.removeItem(at: file) }
            let sample = Process()
            sample.executableURL = URL(fileURLWithPath: "/usr/bin/sample")
            sample.arguments = ["\(ProcessInfo.processInfo.processIdentifier)", "1", "-file", file.path]
            sample.standardOutput = FileHandle.nullDevice
            sample.standardError = FileHandle.nullDevice
            try? sample.run()
            sample.waitUntilExit()
            let text = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
            var seen = Set<String>()
            return text.split(separator: "\n").compactMap { line -> (at: String, in: String)? in
                guard let module = line.range(of: " (in ProjectionsExtractor"),
                    let at = line.split(separator: " ").last, at.contains(".swift:"), seen.insert(String(at)).inserted
                else {
                    return nil
                }
                let function = line[..<module.lowerBound].drop { "+!:| 0123456789".contains($0) }
                return (String(at), String(function))
            }
        #else
            return []
        #endif
    }
}
