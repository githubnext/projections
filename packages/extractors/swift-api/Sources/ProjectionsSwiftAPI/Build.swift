import Foundation
import ProjectionsExtractor

/// A failed build, reported as the extractor protocol's failure report: how many errors the compiler reported and where
/// the first is, at its file, line and column relative to the project, rather than the end of what SwiftPM said. What
/// reaches the report is in the extractor's own words (.decisions/0216-shared-summaries-hold-authored-words.md): the
/// compiler's text stays in the run's log. SwiftPM prints each failed compiler command line, which can be longer than
/// the end of the output a failure keeps, after the compiler's errors, so that end is only `error: Build failed`.
enum Build {
    /// What precedes a compiler error's message on its line, after the location.
    static let errorMarker = ": error: "
    /// The compiler's error for an `import` of a module the toolchain doesn't have, which ``missingModuleHint`` explains.
    private static let missingModule = "no such module"
    /// What a build whose first error is a missing module adds to its summary.
    private static let missingModuleHint =
        "a module it imports isn't available with this toolchain (an Apple framework on Linux, say): guard the import with #if canImport, or extract where the module is available"
    /// The longest module name a missing module's first error names: a longer one isn't named.
    private static let maxModuleName = 64
    /// The first error's message for a compiler error other than a missing module, whose text stays in the run's log.
    private static let compilerError = "a compiler error"
    /// What a build's summary ends with otherwise.
    private static let makeItBuild = "make it build with this swift where extraction runs"

    /// One located compiler error: `path:line:column: error: message`.
    struct CompilerError: Equatable {
        /// Its file: relative to the project when it is in the project, else as the compiler said it.
        var path: String
        var inProject: Bool
        var line: UInt64
        var column: UInt64?
        var message: String

        /// The same error, its path and message the same bytes: a file and a message that differ only in their
        /// Unicode normalization are two, as the compiler's bytes say.
        static func == (left: CompilerError, right: CompilerError) -> Bool {
            Bytes(left.path) == Bytes(right.path) && left.inProject == right.inProject && left.line == right.line
                && left.column == right.column && Bytes(left.message) == Bytes(right.message)
        }
    }

    /// The failure `error` reports, wherever it is in its chain.
    static func failure(in error: any Error) -> ExtractorFailure? {
        if let failure = error as? ExtractorFailure {
            return failure
        } else if let chained = error as? any ChainedError, let underlying = chained.underlyingError {
            return failure(in: underlying)
        }
        return nil
    }

    /// What a tool that ran and failed wrote: a ``ToolError`` that exited or was stopped, or a test's stand-in.
    static func outputs(of error: any Error) -> (standardOutput: Data, standardError: Data)? {
        if let error = error as? ToolError {
            switch error.reason {
            case .exited, .stopped: return (error.standardOutput, error.standardError)
            default: return nil
            }
        } else if let error = error as? ToolFailure {
            return (error.standardOutput, error.standardError)
        }
        return nil
    }

    /// `error`, the failure of `swift package dump-symbol-graph` for a package in the project at `root` (as the
    /// compiler sees it), reported by the compiler errors it said. All it said goes to the run's log whole, where the
    /// failure says the whole error is; when the compiler located an error, the failure is that the build failed with
    /// how many, its first error what kind the first is, at its file when that is in the project. Otherwise `error` is
    /// kept.
    static func failed(_ database: inout SwiftAPI.Database, root: String, _ error: any Error) -> any Error {
        if let failure = failure(in: error) {
            return failure
        }
        guard let outputs = outputs(of: error) else { return error }
        let said =
            "\(String(decoding: outputs.standardOutput, as: UTF8.self))\n\(String(decoding: outputs.standardError, as: UTF8.self))"
        database.log(String(said.drop { $0 == "\n" }.reversed().drop { $0 == "\n" }.reversed()))
        let errors = errors(said, root: root)
        guard let first = errors.first else { return error }
        let count = errors.count == 1 ? "1 compiler error" : "\(errors.count) compiler errors"
        let advice = first.message.startsBytes(with: missingModule) ? missingModuleHint : makeItBuild
        var diagnostic = Diagnostic(authored(first.message))
        if first.inProject {
            diagnostic.path = first.path
            diagnostic.line = Int(first.line)
            diagnostic.column = first.column.map { Int($0) }
        }
        return Extractor.fail("The package's build failed with \(count): \(advice)", first: diagnostic)
    }

    /// A compiler error `message` in the extractor's words, never the compiler's text: `no such module Network` for a
    /// missing module whose name is a Swift identifier, `no such module` for another, and ``compilerError`` for any
    /// other error.
    static func authored(_ message: String) -> String {
        guard let module = message.strippingPrefix(missingModule) else { return compilerError }
        var scalars = Array(module.trimmed.unicodeScalars)
        while scalars.first == "'" {
            scalars.removeFirst()
        }
        while scalars.last == "'" {
            scalars.removeLast()
        }
        var unquoted = String.UnicodeScalarView()
        unquoted.append(contentsOf: scalars)
        let name = String(unquoted)
        return identifier(name) ? "\(missingModule) \(name)" : missingModule
    }

    /// Whether `name` is a Swift identifier of ``maxModuleName`` characters at most: `[A-Za-z_][A-Za-z0-9_]*`.
    private static func identifier(_ name: String) -> Bool {
        let bytes = Array(name.utf8)
        func letter(_ byte: UInt8) -> Bool {
            (UInt8(ascii: "a")...UInt8(ascii: "z")).contains(byte)
                || (UInt8(ascii: "A")...UInt8(ascii: "Z")).contains(byte)
        }
        func digit(_ byte: UInt8) -> Bool { (UInt8(ascii: "0")...UInt8(ascii: "9")).contains(byte) }
        guard bytes.count <= maxModuleName, let first = bytes.first, letter(first) || first == UInt8(ascii: "_") else {
            return false
        }
        return bytes.dropFirst().allSatisfy { letter($0) || digit($0) || $0 == UInt8(ascii: "_") }
    }
}

/// A tool that ran and failed, with what it wrote: what a test runs in place of `swift`, as ``ToolError`` reports a
/// real one.
struct ToolFailure: Error, CustomStringConvertible {
    /// How it ended: `swift exited with exit code 1`.
    let message: String
    let standardOutput: Data
    let standardError: Data

    /// How it ended, with what it said on stderr, as ``ToolError`` describes a tool's failure.
    var description: String {
        standardError.isEmpty ? message : "\(message): \(String(decoding: standardError, as: UTF8.self))"
    }
}
