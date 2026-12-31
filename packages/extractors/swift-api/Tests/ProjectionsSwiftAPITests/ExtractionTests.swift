import Foundation
import ProjectionsExtractor
import Testing

@testable import ProjectionsSwiftAPI

/// The extraction of `{graphs}.symbols` in the fixture `root`, reading `module`.
func imported(_ root: String, _ graphs: String, _ module: String) throws -> Run {
    let ran = run(
        try request(
            root: root, inputs: ["symbolGraphPath": .string("\(graphs).symbols"), "modules": [.string(module)]]))
    _ = try ran.extraction
    return ran
}

@Suite struct ExtractionTests {
    @Test func importsSymbolGraphsAsPublicDeclarationsWithContracts() throws {
        let compatibility = try Fixtures.path("compatibility")
        let after = try imported(compatibility, "after", "Ledger")
        try golden((compatibility as NSString).appendingPathComponent("after.expected.json"), extraction: after)
        let before = try imported(compatibility, "before", "Ledger")
        #expect(try before.ids("swift:").count > 0)
    }

    @Test func dumpSymbolGraphRunsWithTrustForTheLibraryProductsModules() throws {
        let root = (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after")
        let inputs: JSONObject = ["swiftPath": "/opt/swift/bin/swift"]
        // Untrusted, it says so in its own words; the SDK's refusal is its first error.
        let untrusted = run(try request(root: root, inputs: inputs))
        #expect(
            try untrusted.failure.summary
                == "Building the package's symbol graphs runs the project's code, so it needs trust: review the projection, then pass --trust"
        )
        let runs = Recorded()
        let graphs = (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after.symbols")
        let ran = dumping(try request(root: root, inputs: inputs, trusted: true)) { command in
            runs.add([command.tool] + command.arguments)
            if command.arguments.contains("dump-package") {
                return dumpedPackage("Ledger")
            }
            return "Build complete!\nFiles written to \(graphs)\n"
        }
        _ = try ran.entity("swift:Ledger.Ledger")
        #expect(try !ran.ids("swift:").contains("swift:LedgerCore"), "only the library product's module")
        let symbols = runs.all[1]
        #expect(Array(symbols.prefix(3)) == ["/opt/swift/bin/swift", "package", "--package-path"])
        #expect(symbols.contains("--scratch-path"))
        #expect(
            Array(symbols.suffix(5)) == [
                "dump-symbol-graph", "--skip-synthesized-members", "--minimum-access-level", "public",
                "--skip-inherited-docs",
            ])
    }

    @Test func thePackagesCommandsFindSwiftOnThePathABridgeGivesThemWithTrust() throws {
        let root = (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after")
        let graphs = (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after.symbols")
        for toolPath in ["/w/bin:/opt/swift/bin", nil] as [String?] {
            let paths = Recorded()
            let trusted = try request(root: root, inputs: ["swiftPath": "project-swift"], trusted: true)
            let ran = dumping(trusted, toolPath: toolPath) { command in
                paths.add([
                    command.environment["PATH"] ?? "inherited",
                    command.environment["NoDefaultCurrentDirectoryInExePath"] ?? "unset",
                ])
                if command.arguments.contains("dump-package") {
                    return dumpedPackage("Ledger")
                }
                return "Build complete!\nFiles written to \(graphs)\n"
            }
            _ = try ran.entity("swift:Ledger.Ledger")
            let expected = toolPath.map { [$0, "1"] } ?? ["inherited", "unset"]
            #expect(paths.all == Array(repeating: expected, count: 2), "\(toolPath ?? "none")")
        }
    }

    @Test func aDumpThatFailsAfterWritingTheLibrarysGraphsStillCounts() throws {
        let root = (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after")
        let graphs = (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after.symbols")
        func dump(_ modules: JSONValue?) throws -> Run {
            var inputs: JSONObject = ["swiftPath": "/opt/swift/bin/swift"]
            if let modules {
                inputs["modules"] = modules
            }
            return dumping(try request(root: root, inputs: inputs, trusted: true)) { command in
                if command.arguments.contains("dump-package") {
                    return dumpedPackage("Ledger")
                }
                // SwiftPM on Linux: the library's graphs, then a failure for the synthesized test runner.
                throw ToolFailure(
                    message: "swift exited with exit code 1",
                    standardOutput: Data("Files written to \(graphs)\n".utf8),
                    standardError: Data("error: LedgerPackageTests: cannot emit a symbol graph".utf8))
            }
        }
        let ran = try dump(nil)
        _ = try ran.entity("swift:Ledger.Ledger")
        #expect(ran.log.contains("warning:") && ran.log.contains("LedgerPackageTests"), "\(ran.log)")
        // A module the extraction reads without a graph is still a failure.
        let failed = try dump(["Ledger", "Reports"])
        #expect(failed.log.contains("exit code 1"), "\(failed.log)")
        _ = try failed.failure
    }

    @Test func importedGraphsAreTheRevisionsFilesAndEachModuleKeepsItsOwnSymbols() throws {
        // A copy of the graphs with a stale one on disk that isn't one of the revision's files.
        let scratch = try Scratch()
        try scratch.copy(
            (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after.symbols"), to: "graphs")
        try scratch.write("graphs/Stale.symbols.json", "not json")
        let ran = run(
            try request(
                root: scratch.path, inputs: ["symbolGraphPath": "graphs"],
                files: ["graphs/Ledger.symbols.json", "graphs/LedgerCore.symbols.json"]))
        // Ledger re-exports Amount and adds Comparable; LedgerCore's Amount doesn't have it.
        let comparable: JSONValue = ["relation": "implements", "type": "Swift.Comparable"]
        #expect(try ran.entity("swift:Ledger.Amount")["data"]["contract"]["supertypes"].items.contains(comparable))
        #expect(try !ran.entity("swift:LedgerCore.Amount")["data"]["contract"]["supertypes"].items.contains(comparable))
        _ = try ran.entity("swift:Ledger.Amount.<(_:_:)")
        func readonly(_ id: String) throws -> JSONValue? {
            try ran.entity(id)["data"]["contract"].objectValue?["readonly"]
        }
        #expect(try readonly("swift:LedgerCore.Amount.minorUnits") == nil, "a stored var")
        #expect(try readonly("swift:LedgerCore.Amount.currency") == true, "a let")
        #expect(try readonly("swift:Ledger.Account.id") == true, "{ get }")
    }

    @Test func modulesWhoseNamesDifferOnlyInTheirBytesAreTwo() throws {
        // `Café` precomposed and decomposed: equal as Swift strings, two modules as the compiler names them.
        let scratch = try Scratch()
        for (file, name) in [("Precomposed", "Caf\u{E9}"), ("Decomposed", "Cafe\u{301}")] {
            try scratch.write(
                "graphs/\(file).symbols.json",
                #"{"metadata":{"formatVersion":{"major":0,"minor":6,"patch":0}},"module":{"name":"\#(name)"},"symbols":[],"relationships":[]}"#
            )
        }
        let ran = run(
            try request(
                root: scratch.path, inputs: ["symbolGraphPath": "graphs"],
                files: ["graphs/Decomposed.symbols.json", "graphs/Precomposed.symbols.json"]))
        #expect(try ran.ids("swift:Caf").count == 2)
    }

    @Test func declarationsSharingAPathAreOneValidEntityThatTellsThemApart() throws {
        let root = try Fixtures.path("constrained-extensions")
        let ran = try imported(root, "package", "Repro")
        try golden((root as NSString).appendingPathComponent("package.expected.json"), extraction: ran)
        func data(_ id: String) throws -> JSONValue { try ran.entity(id)["data"] }
        func wheres(_ contract: JSONValue) -> [JSONValue] {
            contract["native"]["declarations"].items.map { $0["native"]["where"] }
        }
        // #290: the same static property in two constrained extensions.
        let required = try data("swift:Repro.Validation.required")
        #expect(
            required["signature"]
                == "static let required: Validation<Bool> where Value == Bool\nstatic let required: Validation<Int> where Value == Int"
        )
        let contract = required["contract"]
        #expect(contract["static"] == true)
        #expect(contract.objectValue?["type"] == nil, "the declarations' types differ")
        #expect(
            contract["native"]["declarations"].items.map { $0["type"]["text"] } == [
                "Validation<Bool>", "Validation<Int>",
            ])
        #expect(wheres(contract) == [["Value == Bool"], ["Value == Int"]])
        // Each kind of member, and a conformance constraint.
        for (id, lines) in [
            // The clause goes before accessors, and joins a declaration's own.
            (
                "swift:Repro.Box.subscript(_:)",
                "subscript(index: Int) -> Bool where Value == Bool { get }\nsubscript(index: Int) -> Int where Value == Int { get }\n"
                    + "subscript<K>(key: K) -> Bool where K : Hashable, Value == Bool { get }\n"
                    + "subscript<K>(key: K) -> Int where K : Hashable, Value == Int { get }"
            ),
            (
                "swift:Repro.Box.count(_:)",
                "func count<S>(_ items: S) -> Int where S : Sequence, S.Element == Bool, Value == Bool\n"
                    + "func count<S>(_ items: S) -> Int where S : Sequence, S.Element == Int, Value == Int"
            ),
            (
                "swift:Repro.Box.Element",
                "typealias Element = Bool where Value == Bool\ntypealias Element = Int where Value == Int"
            ),
            (
                "swift:Repro.Box.describe()",
                "func describe() -> String where Value == Bool\nfunc describe() -> String where Value == Int"
            ),
            (
                "swift:Repro.Box.comparable",
                "var comparable: Bool where Value : Equatable { get }\nvar comparable: Bool where Value : Hashable { get }"
            ),
            // A static and an instance property: no extension tells them apart.
            ("swift:Repro.Box.shared", "static var shared: Int { get }\nvar shared: Int { get }"),
            // Overloads in the type itself.
            (
                "swift:Repro.Box.describe(_:)",
                "func describe(_ other: Int) -> String\nfunc describe(_ other: String) -> String"
            ),
            // Members of constrained extensions of another module's type.
            (
                "swift:Repro/extension Swift.Array.total",
                "var total: Int where Element == Int { get }\nvar total: Double where Element == Double { get }"
            ),
        ] {
            #expect(try data(id)["signature"].stringValue == lines, "\(id)")
        }
        let describe = try data("swift:Repro.Box.describe()")["contract"]
        #expect(describe["signatures"].items.count == 2)
        #expect(wheres(describe) == [["Value == Bool"], ["Value == Int"]])
        let comparable = try data("swift:Repro.Box.comparable")["contract"]
        #expect(comparable["type"] == ["text": "Bool"], "a fact they share")
        #expect(wheres(comparable) == [["Value: Equatable"], ["Value: Hashable"]])
        // One declaration keeps its contract as it was.
        #expect(try data("swift:Repro.Validation.isValid")["contract"]["native"] == .null)
    }

    @Test func modulesReexportedFromOutsideThePackageAreAReexportNotItsAPI() throws {
        // The graphs include the dependency's own, DepKit's, as `swift build -emit-symbol-graph` writes them.
        let root = try Fixtures.path("reexports")
        let ran = try imported(root, "package", "Facade")
        try golden((root as NSString).appendingPathComponent("package.expected.json"), extraction: ran)
        try assertReexports(ran)
    }

    @Test func anotherPackageOfTheRepositoryIsNoneOfThePackages() throws {
        // The dependency's sources are in the repository too, beside the package: its declarations, located there, are
        // still a re-export, since only the package's own directory is its.
        let root = Fixtures.root.path
        let files =
            (walk((root as NSString).appendingPathComponent("reexports")).map { "reexports/\($0)" }
            + walk((root as NSString).appendingPathComponent("reexports-dependency")).map {
                "reexports-dependency/\($0)"
            })
            .sorted(by: Bytes.precedes)
        let ran = run(
            try request(
                root: try Paths.canonical(root),
                inputs: [
                    // As the definition may spell it.
                    "packagePath": "./reexports/package/.", "symbolGraphPath": "reexports/package.symbols",
                    "modules": ["Facade"],
                ], files: files))
        try assertReexports(ran)
    }

    @Test func aModuleOfThePackageWhoseGraphIsntImportedStaysFoldedIn() throws {
        // Only Facade's graphs: Core, which Facade re-exports, is still the package's, since its declarations are
        // located in the project's files.
        let scratch = try Scratch()
        let from = try Fixtures.path("reexports")
        try scratch.copy((from as NSString).appendingPathComponent("package"), to: "package")
        try scratch.copy((from as NSString).appendingPathComponent("package.symbols"), to: "package.symbols")
        try FileManager.default.removeItem(
            atPath: (scratch.path as NSString).appendingPathComponent("package.symbols/Core.symbols.json"))
        let ran = try imported(scratch.path, "package", "Facade")
        _ = try ran.entity("swift:Facade.Amount.cents")
        #expect(try !ran.ids("swift:Facade/import ").contains("swift:Facade/import Core"))
    }

    @Test func aFacadeOfReexportsAloneWithItsSourcesReexportsAnImportedDependency() throws {
        // Facade's only source re-exports DepKit and declares nothing, so none of its graph's symbols is located in the
        // project's files; DepKit's graph is imported too. The package's sources are there, so DepKit isn't the
        // package's.
        let scratch = try Scratch()
        let from = try Fixtures.path("reexports")
        try scratch.write(
            "package/Package.swift",
            try String(
                contentsOfFile: (from as NSString).appendingPathComponent("package/Package.swift"), encoding: .utf8))
        try scratch.write("package/Sources/Facade/Exports.swift", "@_exported import DepKit\n")
        try scratch.copy(
            (from as NSString).appendingPathComponent("package.symbols/DepKit.symbols.json"),
            to: "package.symbols/DepKit.symbols.json")
        let facade = try JSONValue.parse(
            try Data(
                contentsOf: URL(
                    fileURLWithPath: (from as NSString).appendingPathComponent("package.symbols/Facade.symbols.json"))))
        let depkit = { (usr: String) in usr.hasPrefix("s:6DepKit") && !usr.contains("6FacadeE") }
        let graph = facade.setting(
            "symbols",
            .array(facade["symbols"].items.filter { $0["identifier"]["precise"].stringValue.map(depkit) ?? false })
        ).setting(
            "relationships",
            .array(facade["relationships"].items.filter { $0["source"].stringValue.map(depkit) ?? false }))
        try scratch.write("package.symbols/Facade.symbols.json", graph.json)
        let ran = try imported(scratch.path, "package", "Facade")
        #expect(try ran.entity("swift:Facade/import DepKit")["kind"] == "re-export")
        #expect(try !ran.ids("swift:").contains("swift:Facade.Widget"))
    }

    @Test func graphsImportedWithoutTheProjectsSourcesKeepThePackagesExtensions() throws {
        let root = try Fixtures.path("constrained-extensions")
        let files = ["Repro.symbols.json", "Repro@Swift.symbols.json"].map { "package.symbols/\($0)" }
        let ran = run(
            try request(root: root, inputs: ["symbolGraphPath": "package.symbols", "modules": ["Repro"]], files: files))
        // The members of constrained extensions of another module's type, whose identifiers don't name their module.
        _ = try ran.entity("swift:Repro/extension Swift.Array.total")
        #expect(try ran.extraction == imported(root, "package", "Repro").extraction)
    }

    @Test func dumpedGraphsTellThePackagesExtensionsByItsFiles() throws {
        // The graphs as dumped in a copy of the package, its dependency checked out in the package's build directory.
        let scratch = try Scratch()
        let package = (scratch.path as NSString).appendingPathComponent("package")
        let graphs = (package as NSString).appendingPathComponent(".build/out/symbolgraph")
        let from = try Fixtures.path("reexports")
        let sources = [
            "Package.swift", "Sources/Core/Core.swift", "Sources/Facade/Facade.swift",
            "Sources/Facade/Extensions.swift",
        ]
        for source in sources {
            try scratch.write(
                "package/\(source)",
                try String(
                    contentsOfFile: (from as NSString).appendingPathComponent("package/\(source)"), encoding: .utf8))
        }
        let dependency = (package as NSString).appendingPathComponent(".build/checkouts/reexports-dependency")
        for name in try FileManager.default.contentsOfDirectory(
            atPath: (from as NSString).appendingPathComponent("package.symbols"))
        where name != "DepKit.symbols.json" {
            // SwiftPM writes no graphs for a dependency's modules.
            let text = try String(
                contentsOfFile: (from as NSString).appendingPathComponent("package.symbols/\(name)"), encoding: .utf8)
            try scratch.write(
                "package/.build/out/symbolgraph/\(name)",
                text.replacingOccurrences(of: "/fixtures/reexports/package", with: uriPath(package))
                    .replacingOccurrences(of: "/fixtures/reexports-dependency", with: uriPath(dependency)))
        }
        let ran = dumping(try request(root: package, inputs: ["swiftPath": "swift"], files: sources, trusted: true)) {
            command in
            if command.arguments.contains("dump-package") {
                return dumpedPackage("Facade")
            }
            return "Build complete!\nFiles written to \(graphs)\n"
        }
        try assertReexports(ran)
        #expect(
            try ran.entity("swift:Facade/extension FoundationNetworking.URLSession.facadeName")["evidence"]
                == [["kind": "source", "source": "Sources/Facade/Extensions.swift", "location": ["line": 4]]])
    }

    @Test func aFailedBuildNamesItsFirstCompilerErrorAndLogsAllItSaid() throws {
        let root = (try Fixtures.path("compatibility") as NSString).appendingPathComponent("after")
        let source = (root as NSString).appendingPathComponent("Sources/Ledger/Ledger.swift")
        func failedDump(_ stderr: String) throws -> Run {
            dumping(try request(root: root, inputs: ["swiftPath": "swift"], trusted: true)) { command in
                if command.arguments.contains("dump-package") {
                    return dumpedPackage("Ledger")
                }
                throw ToolFailure(
                    message: "swift exited with exit code 1", standardOutput: Data(), standardError: Data(stderr.utf8))
            }
        }
        // SwiftPM on Linux: the compiler's error after its progress, then the failed command line and more, then its
        // own.
        let stderr =
            "Building for debugging...\n[9 / 13] Ledger\(source):3:8: error: no such module 'Network'\n 3 | import Network\n   |        `- error: no such module 'Network'\nFailed frontend command:\n/usr/bin/swift-frontend \(String(repeating: "-Xcc -I/scratch/include ", count: 400))\n\(String(repeating: "[Compiling] Ledger.swift\n", count: 100))error: Build failed\nerror: fatalError\n"
        let failed = try failedDump(stderr)
        let (summary, first) = try failed.failure
        #expect(
            summary
                == "The package's build failed with 1 compiler error: a module it imports isn't available with this toolchain (an Apple framework on Linux, say): guard the import with #if canImport, or extract where the module is available"
        )
        // The first error in the extractor's words: the missing module, by its name.
        #expect(first?.path == "Sources/Ledger/Ledger.swift" && first?.line == 3 && first?.column == 8)
        #expect(first?.message == "no such module Network")
        // The run's log holds all it said, the compiler's error and the noise after it included.
        #expect(failed.log.contains(String(stderr.dropLast())))

        // Any other error is only a compiler error, and one outside the project isn't located.
        let other = try failedDump(
            "/scratch/checkouts/Dep/Sources/Dep/Dep.swift:1:5: error: cannot find 'token-s3cr3t' in scope\nerror: Build failed\n"
        )
        let (otherSummary, otherFirst) = try other.failure
        #expect(
            otherSummary
                == "The package's build failed with 1 compiler error: make it build with this swift where extraction runs"
        )
        #expect(otherFirst?.path == nil && otherFirst?.line == nil && otherFirst?.message == "a compiler error")
        #expect(!other.document.json.contains("s3cr3t"))
        #expect(other.log.contains("cannot find 'token-s3cr3t' in scope"))
    }
}

/// `path` as a `file://` URI's path, as Swift writes it into a graph: `/`-separated, a Windows drive's after a `/`
/// (`/C:/dev/package`), so it is valid JSON whatever the platform.
func uriPath(_ path: String) -> String {
    let slashed = Paths.slashed(path)
    return slashed.hasPrefix("/") ? slashed : "/\(slashed)"
}

/// What a package that re-exports a module of its own, a dependency's module and FoundationNetworking draws.
func assertReexports(_ ran: Run) throws {
    // The modules from outside the package are a re-export each, not their declarations.
    for (module, label) in [
        ("swift:Facade/import DepKit", "DepKit"), ("swift:Facade/import FoundationNetworking", "FoundationNetworking"),
    ] {
        let reexport = try ran.entity(module)
        #expect(reexport["kind"] == "re-export")
        #expect(reexport["data"]["signature"].stringValue == "@_exported import \(label)")
        #expect(reexport["data"]["contract"]["source"].stringValue == label)
    }
    let all = try ran.ids("swift:")
    for foreign in [
        "swift:Facade.URLSession", "swift:Facade.URLSession.shared", "swift:Facade.URLCache",
        "swift:Facade.URLCache.memoryCapacity", "swift:Facade.URLRequest", "swift:Facade.URLSessionDelegate",
        "swift:Facade.NSURLSessionTransferSizeUnknown", "swift:Facade.Widget", "swift:Facade.Widget.size",
        "swift:Facade.Describing", "swift:Facade.Describing.summary",
        "swift:Facade/extension Foundation.NSNotification.Name.NSURLCredentialStorageChanged",
        "swift:Facade/extension FoundationEssentials.Date",
        "swift:Facade/extension FoundationEssentials.Date.isDistantPast",
    ] {
        #expect(!all.contains(foreign), "\(foreign)")
    }
    // What the package adds to their types is in extensions of them, as for a module it doesn't re-export.
    for id in [
        "swift:Facade/extension FoundationNetworking.URLSession.facadeName",
        "swift:Facade/extension FoundationNetworking.URLCache.name", "swift:Facade/extension DepKit.Widget.name",
        "swift:Facade/extension Foundation.NSNotification.Name.facadeDidStart",
        // A type declared in such an extension, with its implicit members, and a default implementation of a
        // requirement left out, which is a declaration of its own.
        "swift:Facade/extension FoundationNetworking.URLSession.Mode", "swift:Facade.URLSession.Mode.init(rawValue:)",
        "swift:Facade/extension DepKit.Describing.summary",
        // A module of the package stays folded in, and the compiler's implicit declarations are the package's.
        "swift:Facade.Amount.cents", "swift:Facade.Kind.init(rawValue:)", "swift:Facade.Client.send(_:)",
    ] {
        _ = try ran.entity(id)
    }
    let named: JSONValue = [["relation": "implements", "type": "Facade.Named"]]
    func supertypes(_ id: String) throws -> JSONValue { try ran.entity(id)["data"]["contract"]["supertypes"] }
    #expect(try supertypes("swift:Facade/extension FoundationNetworking.URLCache") == named)
    #expect(try supertypes("swift:Facade/extension DepKit.Widget") == named, "only the conformance the package adds")
    #expect(try supertypes("swift:Facade.Amount") == named)
}

/// The commands a tool stand-in ran.
final class Recorded: @unchecked Sendable {
    private let lock = NSLock()
    private var runs: [[String]] = []

    func add(_ run: [String]) {
        lock.withLock { runs.append(run) }
    }

    var all: [[String]] {
        lock.withLock { runs }
    }
}
