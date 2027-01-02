import Foundation
import ProjectionsExtractor
import Testing

@testable import ProjectionsSwiftAPI

/// The swift-public-api fixtures: Swift packages, the symbol graphs the compiler wrote for them, and the extractions and
/// failures the built-in made of them, pinned.
enum Fixtures {
    static let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent(
            "swift-public-api/tests/fixtures")

    /// The fixture `name`, resolved through links, as the compiler sees it.
    static func path(_ name: String) throws -> String {
        try Paths.canonical(root.appendingPathComponent(name).path)
    }
}

/// A scratch directory, removed when it goes.
final class Scratch {
    let path: String

    init() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("swift-api-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        path = try Paths.canonical(url.path)
    }

    deinit {
        try? FileManager.default.removeItem(atPath: path)
    }

    /// Writes `text` to `relative` in it.
    func write(_ relative: String, _ text: String) throws {
        let file = URL(fileURLWithPath: path).appendingPathComponent(relative)
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data(text.utf8).write(to: file)
    }

    /// Copies the directory `from` to `relative` in it.
    func copy(_ from: String, to relative: String) throws {
        let target = URL(fileURLWithPath: path).appendingPathComponent(relative)
        try FileManager.default.createDirectory(
            at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
        try FileManager.default.copyItem(atPath: from, toPath: target.path)
    }
}

/// Every file under `directory`, relative to it, `/`-separated, in byte order: the revision's files, as the runner
/// lists a checkout's.
func walk(_ directory: String) -> [String] {
    guard let enumerator = FileManager.default.enumerator(atPath: directory) else { return [] }
    var files: [String] = []
    while let relative = enumerator.nextObject() as? String {
        var isDirectory: ObjCBool = false
        let path = (directory as NSString).appendingPathComponent(relative)
        if FileManager.default.fileExists(atPath: path, isDirectory: &isDirectory), !isDirectory.boolValue {
            files.append(relative.replacingOccurrences(of: "\\", with: "/"))
        }
    }
    return files.sorted(by: Bytes.precedes)
}

/// A request for the revision at `root`, listing `files` (else every file under it), with the definition's `inputs`.
func request(root: String, inputs: JSONObject, files: [String]? = nil, trusted: Bool = false) throws -> Data {
    let listing = FileManager.default.temporaryDirectory.appendingPathComponent("listing-\(UUID().uuidString).json")
    try Data(JSONValue.array((files ?? walk(root)).map(JSONValue.string)).json.utf8).write(to: listing)
    var repository: JSONObject = [
        "mode": "in-place", "root": .string(root), "files": ["file": .string(listing.path)],
        "revision": [
            "kind": "commit", "ref": "HEAD", "commit": "0123456789abcdef0123456789abcdef01234567", "dirty": false,
        ],
    ]
    #if os(Windows)
        // On Windows the SDK reads a revision on disk only from the runner's copy with no links in it, which a fixture,
        // holding none, stands in for.
        repository["linkFree"] = ["root": .string(root)]
    #endif
    let request: JSONObject = [
        "protocolVersion": 0,
        "projection": [
            "id": "api", "definition": ["id": "api", "extractor": "swift-public-api", "inputs": .object(inputs)],
        ],
        "repository": .object(repository),
        "capabilities": ["trusted": .bool(trusted), "network": false],
    ]
    return Data(JSONValue.object(request).json.utf8)
}

/// What a run of the extractor made: its extraction or failure, and what it logged.
struct Run {
    let document: JSONValue
    let log: String

    /// The extraction, which the run must have made.
    var extraction: JSONValue {
        get throws {
            guard document["failure"].isNull else {
                throw Unexpected("The extraction failed: \(document.json)")
            }
            return document
        }
    }

    /// The failure, which the run must have reported.
    var failure: (summary: String, first: Diagnostic?) {
        get throws {
            guard let failure = document["failure"].objectValue else { throw Unexpected("It didn't fail") }
            return (
                failure["summary"]?.stringValue ?? "",
                try failure["first"].map { try Diagnostic(json: $0) }
            )
        }
    }

    /// The failure as the Rust built-in wrote it: its summary, then its first error.
    var failureText: String {
        get throws {
            let (summary, first) = try failure
            return first.map { "\(summary). First: \($0)" } ?? summary
        }
    }

    /// The entity `id`, which the extraction must have.
    func entity(_ id: String) throws -> JSONValue {
        guard let entity = try extraction["entities"].items.first(where: { $0["id"].isString(id) }) else {
            throw Unexpected("No \(id)")
        }
        return entity
    }

    /// The IDs of its entities that start with `prefix`.
    func ids(_ prefix: String) throws -> [String] {
        try extraction["entities"].items.compactMap { $0["id"].stringValue }.filter { $0.hasPrefix(prefix) }
    }
}

struct Unexpected: Error, CustomStringConvertible {
    let description: String

    init(_ description: String) {
        self.description = description
    }
}

/// What a tool stand-in answers: its stdout, or a failure with what it wrote (``ToolFailure``).
typealias Tools = @Sendable (ToolCommand) throws -> String

/// Runs `compose` (the built-in's by default) as the extractor does, on `request`, with `tools` in place of `swift`.
func run(
    _ request: Data, _ compose: @escaping (Options) throws -> Pipeline<SwiftAPI.Database> = SwiftAPI.defaults,
    tools: Tools? = nil, toolPath: String? = nil
) -> Run {
    let log = Log()
    let ran = Extractor.run(request: request) { request in
        var database = SwiftAPI.Database(request: request)
        if let tools {
            database.tools = tools
        }
        database.toolPath = toolPath
        database.log = { log.add($0) }
        return try SwiftAPI.extract(database, compose)
    }
    let document = (try? JSONValue.parse(ran.standardOutput)) ?? .null
    return Run(document: document, log: log.text + ran.standardError)
}

/// Runs the built-in as ``run(_:_:tools:)`` does, with `tools` in place of `swift`.
func dumping(_ request: Data, toolPath: String? = nil, _ tools: @escaping Tools) -> Run {
    run(request, tools: tools, toolPath: toolPath)
}

/// What a run logged.
final class Log: @unchecked Sendable {
    private let lock = NSLock()
    private var lines: [String] = []

    func add(_ line: String) {
        lock.withLock { lines.append(line) }
    }

    var text: String {
        lock.withLock { lines.map { $0 + "\n" }.joined() }
    }
}

/// The `dump-package` output of a package whose library product `name` is its target `name`.
func dumpedPackage(_ name: String) -> String {
    JSONValue.object([
        "name": .string(name),
        "products": [["name": .string(name), "type": ["library": ["automatic"]], "targets": [.string(name)]]],
        "dependencies": [], "targets": [],
    ]).json
}

/// `value` as Rust's `serde_json::to_string_pretty` writes it: two-space indents, members in byte order of their names.
func serdePretty(_ value: JSONValue, indent: String = "") -> String {
    let inner = indent + "  "
    switch value {
    case .array(let items) where !items.isEmpty:
        return "[\n" + items.map { inner + serdePretty($0, indent: inner) }.joined(separator: ",\n") + "\n\(indent)]"
    case .object(let object) where !object.isEmpty:
        return "{\n"
            + object.keys.sorted(by: Bytes.precedes).map {
                inner + Rust.serdeString($0) + ": " + serdePretty(object[$0]!, indent: inner)
            }.joined(separator: ",\n") + "\n\(indent)}"
    case .array: return "[]"
    case .object: return "{}"
    default: return value.serdeCompact
    }
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
func golden(_ path: String, _ actual: String) throws {
    if ProcessInfo.processInfo.environment["PROJECTIONS_UPDATE_GOLDEN"] == "1" {
        try Data(actual.utf8).write(to: URL(fileURLWithPath: path))
        return
    }
    let expected = try String(contentsOfFile: path, encoding: .utf8)
    #expect(expected.utf8.elementsEqual(actual.utf8), "\(path) differs from the output:\n\(actual)")
}

/// Compares the extraction `run` made with the golden at `path`, as Rust's `testing::golden` writes it.
func golden(_ path: String, extraction run: Run) throws {
    try golden(path, serdePretty(try run.extraction) + "\n")
}
