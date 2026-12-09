// Extractor for the "{{id}}" projection.
//
// Projections runs this script with a request on stdin and reads one
// extraction from stdout: the entities and relationships that matter in this
// codebase, as data. `projections help authoring` explains the whole loop.
//
// The starter describes each top-level directory and how many files it holds.
// Replace it with the facts this projection is about.
//
// Rules: read the examined revision only through request.repository.root, never
// the network or the clock, and sort what you emit, so the same revision always
// gives the same extraction. Give items IDs that stay stable when unrelated
// things change ("route:GET /orders", not a list position).
//
// This projection's project (the directory holding its definition) is
// request.repository.project in that root, empty for the repository's root.
// The definition's paths and inputs are relative to it; so are evidence paths.
//
// Swift has no Projections extractor SDK yet, so this script speaks the
// protocol directly (docs/contracts/extractors.md): it decodes the request and
// encodes the extraction with Foundation, and needs nothing installed.

import Foundation

struct Request: Decodable {
    struct Repository: Decodable {
        let mode: String
        let root: String
        let project: String?
    }

    let repository: Repository
}

struct Evidence: Encodable {
    let kind: String
    let source: String
}

struct Entity: Encodable {
    let id: String
    let kind: String
    let label: String
    let data: [String: Int]
    let evidence: [Evidence]
}

struct Relationship: Encodable {
    let id: String
    let kind: String
    let from: String
    let to: String
}

struct Extraction: Encodable {
    let protocolVersion = 0
    let schema = "graph/v0"
    let entities: [Entity]
    let relationships: [Relationship]
}

struct Failure: Error, CustomStringConvertible {
    let description: String
}

func fail(_ error: Error) -> Never {
    FileHandle.standardError.write(Data("\(error)\n".utf8))
    exit(1)
}

// The program `name` on PATH, as a shell finds it.
func onPath(_ name: String) throws -> URL {
    #if os(Windows)
    let (separator, suffix): (Character, String) = (";", ".exe")
    #else
    let (separator, suffix): (Character, String) = (":", "")
    #endif
    for directory in (ProcessInfo.processInfo.environment["PATH"] ?? "").split(separator: separator) {
        let program = URL(fileURLWithPath: String(directory)).appendingPathComponent(name + suffix)
        if FileManager.default.isExecutableFile(atPath: program.path) {
            return program
        }
    }
    throw Failure(description: "\(name) is not on PATH")
}

// Whether `path` is a regular file or a symlink: not a directory, nor a submodule.
func isFile(_ path: String) -> Bool {
    let type = (try? FileManager.default.attributesOfItem(atPath: path))?[.type] as? FileAttributeType
    return type == .typeRegular || type == .typeSymbolicLink
}

// The revision's files under root, relative to it and /-separated. A copy of
// another commit ("materialized" mode) holds the revision's files and nothing
// else, and has no .git: every file under root is one. A checkout (the working
// tree, or a workspace) also holds ignored files such as installed
// dependencies, so its files are what Git lists there.
func files(mode: String, root: String) throws -> [String] {
    let base = URL(fileURLWithPath: root, isDirectory: true)
    if mode == "materialized" {
        return try FileManager.default.subpathsOfDirectory(atPath: root)
            .filter { isFile(base.appendingPathComponent($0).path) }
            .map { $0.replacingOccurrences(of: "\\", with: "/") }
    }
    let git = Process()
    git.executableURL = try onPath("git")
    git.arguments = ["-c", "core.fsmonitor=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard"]
    git.currentDirectoryURL = base
    let output = Pipe()
    git.standardOutput = output
    try git.run()
    let listed = output.fileHandleForReading.readDataToEndOfFile()
    git.waitUntilExit()
    guard git.terminationStatus == 0 else {
        throw Failure(description: "git ls-files failed in \(root)")
    }
    // A conflicted file is listed once per stage, a tracked file deleted from the working tree is listed too, and a
    // nested repository as name/.
    var seen = Set<String>()
    return String(decoding: listed, as: UTF8.self).split(separator: "\0").map(String.init).filter { name in
        !name.hasSuffix("/") && isFile(base.appendingPathComponent(name).path) && seen.insert(name).inserted
    }
}

do {
    let request = try JSONDecoder().decode(Request.self, from: FileHandle.standardInput.readDataToEndOfFile())
    // Listed from the repository's root, so a revision from before a nested project existed has no files in it.
    let listed = try files(mode: request.repository.mode, root: request.repository.root)
    let project = request.repository.project ?? ""
    let prefix = project.isEmpty ? "" : project + "/"
    var counts: [String: Int] = [:]
    for path in listed where path.hasPrefix(prefix) {
        let parts = path.dropFirst(prefix.count).split(separator: "/", maxSplits: 1)
        if parts.count == 2, !parts[0].hasPrefix(".") {
            counts[String(parts[0]), default: 0] += 1
        }
    }
    let entities = counts.keys.sorted().map { name in
        Entity(
            id: "directory:\(name)",
            kind: "directory",
            label: name,
            data: ["files": counts[name] ?? 0],
            evidence: [Evidence(kind: "file", source: name)]
        )
    }
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
    let extraction = Extraction(entities: entities, relationships: [])
    FileHandle.standardOutput.write(try encoder.encode(extraction))
    FileHandle.standardOutput.write(Data("\n".utf8))
} catch {
    fail(error)
}
