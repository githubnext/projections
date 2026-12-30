import Foundation
import ProjectionsExtractor

#if canImport(Glibc)
    import Glibc
#elseif canImport(Musl)
    import Musl
#elseif canImport(Darwin)
    import Darwin
#endif

/// The graphs stage's work: the symbol graphs the revision holds, or those `swift package dump-symbol-graph` writes for
/// the package (with trust), and the modules to read.
enum Dumps {
    /// The largest symbol graph read.
    static let maxGraphBytes = 32 * 1024 * 1024

    /// What the graphs stage reads: see ``SwiftAPI/graphs(package:graphs:modules:)``. A revision without the package
    /// or the graphs has none.
    static func readGraphs(_ database: inout SwiftAPI.Database, package: String, graphs: Graphs, modules: [String]?)
        throws
    {
        try Options.check(package: package, graphs: graphs, modules: modules)
        // As the project's files are written (`./package/` is `package`), so it is compared with them.
        let package = normalized(package)
        let request = database.request
        let declared: String
        let imported: Bool
        switch graphs {
        case .imported(let path): (imported, declared) = (true, path)
        case .dumped: (imported, declared) = (false, package)
        }
        let manifest = Bytes.same(package, ".") ? "Package.swift" : "\(package.strippingSuffixes("/"))/Package.swift"
        // A revision without the package or the graphs (before they were added) has no API.
        if !(try request.subjectExists(imported ? declared : manifest)) {
            return
        }
        let requested = modules.map { Set($0.map(Bytes.init)) }
        let read: [JSONValue]
        let chosen: Set<Bytes>
        var absolute: String?
        switch graphs {
        case .imported:
            read = try revisionGraphs(request, declared)
            chosen = requested ?? Set(read.compactMap { $0["module"]["name"].stringValue }.map(Bytes.init))
        case .dumped(let swift, let scratch):
            let directory: String
            do {
                directory = try Paths.canonical(Paths.beneath(try request.root, package, allowMissing: false))
            } catch {
                throw failing(Options.packagePath, path: nil, error)
            }
            let (dumpedGraphs, libraries) = try dumped(
                &database, swift: swift, scratch: scratch, directory: directory, manifestPath: manifest,
                requested: requested)
            read = dumpedGraphs
            chosen = requested ?? libraries
            absolute = Paths.slashed(directory)
        }
        database.graphs = read
        database.modules = chosen.sorted().map(\.text)
        database.sources = Sources(absolute: absolute, base: imported ? "." : package)
        database.package = package
    }

    /// `package` (`inputs.packagePath`) as the project's files are written: `/`-separated (a Windows path's `\\` read
    /// as one), with no `.` or empty segment, and `"."` for the root.
    static func normalized(_ package: String) -> String {
        // Split by bytes: a `/` before a combining mark is one Character with it, never a separator Swift would split.
        let segments = Paths.slashed(package).utf8.split(separator: UInt8(ascii: "/"), omittingEmptySubsequences: false)
            .map { String(decoding: $0, as: UTF8.self) }
            .filter { !$0.isEmpty && !Bytes.same($0, ".") }
        return segments.isEmpty ? "." : segments.joined(separator: "/")
    }

    /// Whether a project file is Swift source: a `.swift` file other than a package manifest (`Package.swift`, or a
    /// version-specific `Package@swift-5.9.swift`).
    static func swiftSource(_ file: String) -> Bool {
        let name = file.splitLast("/")?.1 ?? file
        return name.endsBytes(with: ".swift") && !Bytes.same(name, "Package.swift")
            && !name.startsBytes(with: "Package@swift")
    }

    /// Whether a symbol graph location's `uri` is one of the project's `files`: the package's directory as the compiler
    /// saw it, when it was dumped here, else any directory, for graphs generated elsewhere.
    static func projectFile(_ uri: String, _ sources: Sources, _ files: Set<Bytes>) -> Bool {
        guard let path = Fragments.uriPath(uri) else { return false }
        guard let absolute = sources.absolute else {
            let bytes = Array(path.utf8)
            return bytes.indices.contains {
                bytes[$0] == UInt8(ascii: "/") && files.contains(Bytes(path.bytes($0 + 1, bytes.count)))
            }
        }
        guard let relative = path.strippingPrefix(absolute)?.strippingPrefix("/") else { return false }
        if sources.base.isEmpty || Bytes.same(sources.base, ".") {
            return files.contains(Bytes(relative))
        }
        return files.contains(Bytes("\(sources.base.strippingSuffixes("/"))/\(relative)"))
    }

    /// The `*.symbols.json` files directly in the revision's `folder`, read through the revision's files: an ignored or
    /// untracked graph beside them is not part of the revision, so it never changes the API.
    static func revisionGraphs(_ request: Request, _ folder: String) throws -> [JSONValue] {
        let prefix = folder.strippingSuffixes("/") + "/"
        let files = try request.files().filter { file in
            file.endsBytes(with: ".symbols.json") && file.strippingPrefix(prefix).map { !$0.containsBytes("/") } == true
        }
        if files.isEmpty {
            throw Extractor.fail(
                "inputs.symbolGraphPath holds no symbol graphs: generate the *.symbols.json files there, or set it to the directory that holds them",
                first: Diagnostic("\(folder) holds no *.symbols.json symbol graphs in the revision"))
        }
        return try files.map { file in
            let bytes = try request.readBytes(file, maxBytes: maxGraphBytes)
            do {
                guard let text = String(validating: bytes, as: UTF8.self) else { throw InputError("Not UTF-8") }
                do {
                    return try JSONValue.parse(text)
                } catch {
                    throw InputError("Not a symbol graph: \(error)")
                }
            } catch {
                throw failing(
                    "An imported symbol graph doesn't parse: generate the symbol graphs again", path: file, error)
            }
        }
    }

    /// Runs `swift package dump-symbol-graph` for the package in `directory` and reads every graph it wrote, with the
    /// targets of the package's library products (from `swift package dump-package` of its project-relative
    /// `manifestPath`). A run that fails after writing the graphs of every module the extraction reads (`requested`,
    /// else the library targets) still counts, with the failure as a warning: on Linux SwiftPM can't emit graphs for
    /// the test modules it synthesizes, and exits 1 for that alone.
    private static func dumped(
        _ database: inout SwiftAPI.Database, swift: String, scratch given: String?, directory: String,
        manifestPath: String,
        requested: Set<Bytes>?
    ) throws -> ([JSONValue], Set<Bytes>) {
        let request = database.request
        do {
            try request.requireTrust()
        } catch {
            throw failing(
                "Building the package's symbol graphs runs the project's code, so it needs trust: review the projection, then pass --trust",
                path: nil, error)
        }
        var temporary: String?
        defer {
            if let temporary {
                try? FileManager.default.removeItem(atPath: temporary)
            }
        }
        let scratch: String
        if let given {
            do {
                scratch = try Paths.beneath(directory, given, allowMissing: true)
            } catch {
                throw failing(Options.scratchPath, path: nil, error)
            }
        } else {
            let created = FileManager.default.temporaryDirectory.appendingPathComponent(
                "symbolgraph-\(UUID().uuidString)")
            try FileManager.default.createDirectory(at: created, withIntermediateDirectories: true)
            temporary = created.path
            scratch = created.path
        }
        let resolved = FileManager.default.fileExists(
            atPath: (directory as NSString).appendingPathComponent("Package.resolved"))
        // Run with trust, they find the toolchain the repository selects on the extractor's PATH's absolute directories,
        // which a bridge that confines the program's own gives them (`toolPath`), with Windows never searching the
        // working directory first, as the program's own runs.
        let toolPath = database.toolPath.map { ["PATH": $0, "NoDefaultCurrentDirectoryInExePath": "1"] } ?? [:]
        func package(_ command: [String], _ purpose: String) -> ToolCommand {
            ToolCommand(
                swift,
                ["package", "--package-path", directory, "--scratch-path", scratch]
                    + (resolved ? ["--force-resolved-versions"] : []) + command,
                purpose: purpose, workingDirectory: directory, environment: toolPath)
        }
        let described = try database.tools(package(["dump-package"], "Evaluating the Swift package's manifest"))
        let document = try JSONValue.parse(described)
        let libraries: Set<Bytes>
        do {
            libraries = try Manifest.libraryTargets(document)
        } catch {
            throw failing(
                Manifest.unread, path: manifestPath,
                InputError("Not the `swift package dump-package` output this extractor reads: \(error)"))
        }
        let output: String
        let failure: (any Error)?
        do {
            output = try database.tools(
                package(
                    [
                        "dump-symbol-graph", "--skip-synthesized-members", "--minimum-access-level", "public",
                        "--skip-inherited-docs",
                    ], "Building the package's symbol graphs"))
            failure = nil
        } catch {
            // A failed build is reported by its compiler errors, which the end of what SwiftPM said can leave out. Only
            // a private build directory is fresh, so only its graphs are this run's.
            guard temporary != nil else {
                throw Build.failed(&database, root: Paths.slashed(try request.root), error)
            }
            guard let said = Build.outputs(of: error) else { throw error }
            output = String(decoding: said.standardOutput, as: UTF8.self)
            failure = error
        }
        let written = output.split(whereSeparator: \.isNewline).lazy.compactMap {
            String($0).trimmed.strippingPrefix("Files written to ")
        }.first
        let read: Result<[JSONValue], any Error> = Result {
            guard let folder = written ?? find(scratch) else {
                throw InputError("`swift package dump-symbol-graph` wrote no symbol graphs")
            }
            return try graphs(folder)
        }
        guard let failure else {
            do {
                return (try read.get(), libraries)
            } catch {
                throw failing(
                    "swift package dump-symbol-graph wrote no symbol graphs this extractor reads: check that swift build builds the package, or import symbol graphs with inputs.symbolGraphPath",
                    path: nil, error)
            }
        }
        let root = Paths.slashed(try request.root)
        guard case .success(let graphs) = read else {
            throw Build.failed(&database, root: root, failure)
        }
        let writtenModules = Set(graphs.compactMap { $0["module"]["name"].stringValue }.map(Bytes.init))
        let wanted = requested ?? libraries
        if wanted.isEmpty || !wanted.isSubset(of: writtenModules) {
            throw Build.failed(&database, root: root, failure)
        }
        database.log(
            "warning: `swift package dump-symbol-graph` failed but wrote the symbol graphs of \(wanted.sorted().map(\.text).joined(separator: ", ")): \(failure)"
        )
        return (graphs, libraries)
    }
}

/// `error` reported as failing for `summary`, its own text the first error's message, at `path` when it names one. An
/// error that already reports a failure is kept, so the more precise summary wins.
func failing(_ summary: String, path: String?, _ error: any Error) -> any Error {
    if let failure = Build.failure(in: error) {
        return failure
    }
    return Extractor.fail(summary, first: Diagnostic("\(error)", path: path))
}
