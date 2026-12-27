import Foundation
import Testing

/// A test still running after ``Watchdog/limit`` ends the run, naming it and, on macOS, sampling every thread's stack,
/// rather than holding CI until the job times out with nothing said.
struct Watched: SuiteTrait, TestTrait, TestScoping {
    var isRecursive: Bool { true }

    func provideScope(
        for test: Test, testCase: Test.Case?, performing function: @Sendable () async throws -> Void
    ) async throws {
        guard !test.isSuite else {
            return try await function()
        }
        let started = Watchdog.shared.started("\(test.id)")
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
        let lines = tests.map { "  \($0.0), running for \(Int($0.1)) s" }.joined(separator: "\n")
        FileHandle.standardError.write(Data("error: a test hung; the tests still running:\n\(lines)\n".utf8))
        #if os(macOS)
            let sample = Process()
            sample.executableURL = URL(fileURLWithPath: "/usr/bin/sample")
            sample.arguments = ["\(ProcessInfo.processInfo.processIdentifier)", "1", "-file", "/dev/stderr"]
            sample.standardOutput = FileHandle.standardError
            sample.standardError = FileHandle.standardError
            try? sample.run()
            sample.waitUntilExit()
        #endif
        abort()
    }
}
