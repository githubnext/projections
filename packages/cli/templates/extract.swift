// Extractor for the "{{id}}" projection.
//
// Projections runs this script with a request on stdin and reads one
// extraction from stdout: the entities and relationships that matter in this
// codebase, as data. `projections help authoring` explains the whole loop.
//
// The starter describes each top-level directory and the kinds of file it holds
// (their extensions): facts about the directory itself, so adding a file of a
// kind it already holds leaves it unchanged.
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
        struct Files: Decodable {
            let file: String?
        }

        let mode: String
        let root: String
        let project: String?
        let files: Files?
        let buildOutputs: [String]?
        let scope: [String]?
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
    let data: [String: [String]]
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

// Files and symlinks under `directory`, /-separated and relative to it, without following symlinked directories.
func walk(_ directory: URL, _ prefix: String = "") throws -> [String] {
    var names: [String] = []
    for entry in try FileManager.default.contentsOfDirectory(atPath: directory.path) {
        let url = directory.appendingPathComponent(entry)
        let type = (try FileManager.default.attributesOfItem(atPath: url.path))[.type] as? FileAttributeType
        if type == .typeDirectory {
            names += try walk(url, prefix + entry + "/")
        } else if type == .typeRegular || type == .typeSymbolicLink {
            names.append(prefix + entry)
        }
    }
    return names
}

// What Git lists in the checkout `root`: tracked files and untracked ones it doesn't ignore.
func gitFiles(_ root: URL) throws -> [String] {
    let git = Process()
    git.executableURL = try onPath("git")
    git.arguments = ["-c", "core.fsmonitor=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard"]
    git.currentDirectoryURL = root
    let output = Pipe()
    git.standardOutput = output
    try git.run()
    let listed = output.fileHandleForReading.readDataToEndOfFile()
    git.waitUntilExit()
    guard git.terminationStatus == 0 else {
        throw Failure(description: "git ls-files failed in \(root.path)")
    }
    // A tracked file deleted from the working tree is listed too, and a nested repository as name/.
    return String(decoding: listed, as: UTF8.self).split(separator: "\0").map(String.init).filter { name in
        !name.hasSuffix("/") && isFile(root.appendingPathComponent(name).path)
    }
}

// The project's files in the examined revision, project-relative and /-separated, as the other languages' SDKs give
// them (`request.files()`): the list the runner made before any prepare step ran (repository.files.file) when it gives
// one, else what Git lists in a checkout or every file in a copy of another commit ("materialized" mode, which has no
// .git); then the build output the definition declares (repository.buildOutputs); only those in repository.scope when
// it declares one. Listed from the repository's root, so a revision from before a nested project existed has none.
func files(_ repository: Request.Repository) throws -> Set<String> {
    let root = URL(fileURLWithPath: repository.root, isDirectory: true)
    var names: [String]
    if let listing = repository.files?.file {
        names = try JSONDecoder().decode([String].self, from: Data(contentsOf: URL(fileURLWithPath: listing)))
    } else if repository.mode == "materialized" {
        names = try walk(root)
    } else {
        names = try gitFiles(root)
    }
    names += repository.buildOutputs ?? []
    let project = repository.project ?? ""
    let prefix = project.isEmpty ? "" : project + "/"
    let inScope = { (path: String) in
        repository.scope.map { scope in scope.contains { path == $0 || path.hasPrefix($0 + "/") } } ?? true
    }
    return Set(names.filter { $0.hasPrefix(prefix) && inScope($0) }.map { String($0.dropFirst(prefix.count)) })
}

do {
    let request = try JSONDecoder().decode(Request.self, from: FileHandle.standardInput.readDataToEndOfFile())
    var kinds: [String: Set<String>] = [:]
    for file in try files(request.repository) {
        let parts = file.split(separator: "/", maxSplits: 1)
        guard parts.count == 2, !parts[0].hasPrefix(".") else { continue }
        let directory = String(parts[0])
        let name = parts[1].split(separator: "/").last.map(String.init) ?? ""
        var held = kinds[directory] ?? []
        if let dot = name.lastIndex(of: "."), dot > name.startIndex {
            held.insert(String(name[dot...]))
        }
        kinds[directory] = held
    }
    let entities = kinds.keys.sorted().map { name in
        Entity(
            id: "directory:\(name)",
            kind: "directory",
            label: name,
            data: ["extensions": (kinds[name] ?? []).sorted()],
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
