import Foundation
import ProjectionsExtractor

/// The core of the `swift-public-api` built-in, public so a team composes its own API conventions on top of it rather
/// than fork it: the public declarations of a Swift package's modules, with their contract facts, from the compiler's
/// symbol graphs. It runs the project's own `swift package dump-symbol-graph` (with trust), which builds the package and
/// writes one symbol graph per module, or imports graphs generated elsewhere (by `swift build -emit-symbol-graph`,
/// `xcodebuild` or `swift-symbolgraph-extract`).
///
/// The built-in is ``defaults(_:)``, a composition of named stages over a ``Database``, each made by its factory:
/// ``graphs(package:graphs:modules:)`` (``stageGraphs``) reads or dumps the symbol graphs and chooses the modules
/// (``Options``), ``reexports()`` (``stageReexports``) leaves out what they re-export from outside the package, and
/// ``declarations()`` (``stageDeclarations``) converts their public symbols into `api/v0` declarations. A team's
/// conventions are stages of its own: one before ``stageDeclarations`` can leave symbols out of the API (its
/// underscored or `@_spi` declarations, say) or mark them; one after it can annotate the declarations. ``run(_:)`` runs
/// a composition as an extractor.
///
/// ```swift
/// import ProjectionsExtractor
/// import ProjectionsSwiftAPI
///
/// // Declarations whose names start with an underscore are the package's own, though public.
/// let underscored = Stage<SwiftAPI.Database>("underscored") { database in
///     SwiftAPI.retainSymbols(&database.graphs) { !SwiftAPI.declaredName($0).hasPrefix("_") }
/// }
/// SwiftAPI.run { try SwiftAPI.defaults($0).before(SwiftAPI.stageDeclarations, underscored) }
/// ```
public enum SwiftAPI {
    /// The built-in's name.
    public static let extractor = "swift-public-api"

    /// Reads or dumps the symbol graphs, and chooses the modules whose declarations are the API.
    public static let stageGraphs = "swift-public-api/graphs"
    /// Leaves out what the package's modules re-export from outside the package, a `re-export` declaration each.
    public static let stageReexports = "swift-public-api/re-exports"
    /// Converts the modules' public symbols into declarations with their contract facts.
    public static let stageDeclarations = "swift-public-api/declarations"

    /// The graphs stage (``stageGraphs``): the symbol graphs `graphs` imports, or dumps for the package in `package`,
    /// and the modules `modules` names, else those the graphs or the package show (``Options``).
    public static func graphs(package: String, graphs: Graphs, modules: [String]?) -> Stage<SwiftAPI.Database> {
        Stage(stageGraphs) { database in
            try Dumps.readGraphs(&database, package: package, graphs: graphs, modules: modules)
        }
    }

    /// The re-exports stage (``stageReexports``): leaves out of the graphs the declarations of the modules the package
    /// re-exports from outside it, each such module a `re-export` declaration of the module that re-exports it.
    public static func reexports() -> Stage<SwiftAPI.Database> {
        Stage(stageReexports) { database in try separateReexports(&database) }
    }

    /// The declarations stage (``stageDeclarations``): each module's public symbols as declarations.
    public static func declarations() -> Stage<SwiftAPI.Database> {
        Stage(stageDeclarations) { database in
            let (entities, relationships) = try Model.api(
                database.graphs, modules: database.modules, sources: database.sources)
            database.entities += entities
            database.relationships += relationships
        }
    }

    /// The `swift-public-api` built-in: its stages, in order, the graphs stage given `options`.
    ///
    /// - Throws: Never: its stages' names are distinct.
    public static func defaults(_ options: Options) throws -> Pipeline<SwiftAPI.Database> {
        try Pipeline([
            graphs(package: options.package, graphs: options.graphs, modules: options.modules), reexports(),
            declarations(),
        ])
    }

    /// The extraction `compose(options)` makes of the revision `request` examines, the definition's inputs read into
    /// ``Options`` first: the built-in's, for ``defaults(_:)``.
    ///
    /// - Throws: ``ExtractorFailure`` for an input that isn't what it must be or what a stage found wrong,
    ///   ``ProtocolError`` for a composition that names a stage it doesn't have, and ``StageError`` for a stage that
    ///   failed otherwise.
    public static func extract(_ request: Request, _ compose: (Options) throws -> Pipeline<SwiftAPI.Database>) throws
        -> Extraction
    {
        try extract(SwiftAPI.Database(request: request), compose)
    }

    static func extract(_ database: SwiftAPI.Database, _ compose: (Options) throws -> Pipeline<SwiftAPI.Database>)
        throws
        -> Extraction
    {
        let pipeline = try compose(try Options(definition: database.request.definition))
        var database = database
        try pipeline.run(&database)
        var metadata = database.metadata
        metadata["ecosystem"] = "swift"
        let document: JSONObject = [
            "protocolVersion": .number(JSONNumber(Contract.protocolVersion)), "schema": "api/v0",
            "entities": .array(database.entities), "relationships": .array(database.relationships),
            "metadata": .object(metadata),
        ]
        return try JSONValue.object(document).decode()
    }

    /// Runs `compose(options)` as an extractor process: reads the request on stdin and writes the extraction on stdout
    /// (see ``Extractor/run(summaries:_:)``). The built-in is `run(defaults)`.
    public static func run(_ compose: (Options) throws -> Pipeline<SwiftAPI.Database>) -> Never {
        Extractor.run { request in try extract(request, compose) }
    }

    /// Leaves out of `graphs` the symbols `keep` rejects, in any graph, and what can't be part of the API without them:
    /// their members, extensions and requirements, and the default implementations of a rejected requirement (which
    /// would otherwise stand in its place). Every relationship from or to one left out is dropped, in every graph. A
    /// stage before ``stageDeclarations`` leaves symbols out of the API with it.
    public static func retainSymbols(_ graphs: inout [JSONValue], _ keep: (JSONValue) throws -> Bool) rethrows {
        try Retained.retain(&graphs, keep)
    }

    /// The name a symbol declares, its path's last component: `_Storage` for `Box._Storage`. A symbol's title can be
    /// qualified, so a convention about names reads this.
    public static func declaredName(_ symbol: JSONValue) -> String {
        symbol["pathComponents"].arrayValue?.last?.stringValue ?? ""
    }

    /// The module a Swift symbol is declared in, from its precise identifier (USR): the module of the innermost
    /// extension it is in, `Facade` in `s:20FoundationNetworking10URLSessionC6FacadeE10facadeNameSSvp`, a constrained
    /// extension's included (`Repro` in `s:Sa5ReproSiRszlE5totalSivp`, before its generic signature), else the module
    /// its identifier starts in, `FoundationNetworking` in `s:20FoundationNetworking10URLSessionC`. nil when the
    /// identifier doesn't say: a C or Objective-C declaration's, an extension block of conformances alone, or one with
    /// an identifier Swift's demangler wouldn't read.
    public static func declaringModule(_ symbol: JSONValue) -> String? {
        let constrained = !(symbol["swiftExtension"]["constraints"].arrayValue?.isEmpty ?? true)
        guard let usr = symbol["identifier"]["precise"].stringValue else { return nil }
        return Mangled.declaredIn(usr, constrained: constrained)
    }

    /// Leaves out of each graph the symbols declared outside the `package`'s modules, and returns the modules each
    /// graph's module re-exports from outside it, by the identifiers of what it leaves out (``declaringModule(_:)``):
    /// a record for each module, in the byte order of its name, so two names Swift's `String` holds equal (`Café`
    /// precomposed and decomposed) stay two.
    ///
    /// A symbol is the package's when the module that declares it is one of the package's; when its identifier doesn't
    /// say, when `located` accepts its location's URI (it is in the package's own files); and when it is a member of one
    /// of the package's, as a type's implicit initializer is, unless its identifier names another module. The members
    /// and conformances the package adds to a type left out move to an extension block of that type, as the compiler
    /// writes them when it doesn't re-export the type's module, so they are the same declarations either way; a default
    /// implementation of a requirement left out is a declaration of its own. A conformance the package adds to a
    /// protocol outside it can't be told from the type's own, so it is left out with the type.
    public static func leaveOutReexported(
        _ graphs: inout [JSONValue], package: [String], located: (String) -> Bool
    ) -> [(module: String, sources: [String])] {
        let reexported = Reexports.leaveOut(&graphs, package: Set(package.map(Bytes.init)), located: located)
        return reexported.keys.sorted().map { module in
            (module: module.text, sources: (reexported[module] ?? []).sorted().map(\.text))
        }
    }

    /// The re-exports stage's work: see ``reexports()``. The package's modules are every graph's when they were dumped
    /// here, since SwiftPM writes none for dependencies. Imported graphs can hold its dependencies' too, so the
    /// package's are then the modules read and those that declare something in the package's files (the project's under
    /// its directory, never another package's beside it). Graphs imported without the package's sources (no Swift file
    /// but manifests under its directory) can't tell, so every graph's module is the package's and every location is in
    /// it; with its sources, a module that declares nothing there (a facade of re-exports alone) is still the package's
    /// only when it was read.
    static func separateReexports(_ database: inout Database) throws {
        if database.graphs.isEmpty {
            return
        }
        // The package's own files: another package of the repository (a dependency beside it) is none of its.
        let directory = database.package.strippingSuffixes("/")
        let files = Set(
            try database.request.files().filter { file in
                directory.isEmpty || Bytes.same(directory, ".")
                    || file.strippingPrefix(directory)?.startsBytes(with: "/") == true
            }.map(Bytes.init))
        let sources = database.sources
        let inFiles = { (uri: String) in Dumps.projectFile(uri, sources, files) }
        let graphed = Set(database.graphs.compactMap { $0["module"]["name"].stringValue }.map(Bytes.init))
        // The modules that declare something the compiler located in the project's files, whichever graph holds it (a
        // module whose own graph wasn't imported included).
        var sourced = Set<Bytes>()
        for symbol in database.graphs.flatMap({ $0["symbols"].items }) {
            if let uri = symbol["location"]["uri"].stringValue, inFiles(uri), let module = declaringModule(symbol) {
                sourced.insert(Bytes(module))
            }
        }
        let withoutSources = !files.contains { Dumps.swiftSource($0.text) }
        let package: Set<Bytes>
        let anywhere: Bool
        if sources.absolute != nil {
            (package, anywhere) = (graphed, false)
        } else if withoutSources {
            (package, anywhere) = (graphed, true)
        } else {
            (package, anywhere) = (Set(database.modules.map(Bytes.init)).union(sourced), false)
        }
        let reexported = Reexports.leaveOut(&database.graphs, package: package) { anywhere || inFiles($0) }
        let read = Set(database.modules.map(Bytes.init))
        for module in reexported.keys.sorted() where read.contains(module) {
            for source in reexported[module]!.sorted() {
                let id = "swift:\(module)/import \(source)"
                database.entities.append(
                    .object([
                        "id": .string(id), "kind": "re-export", "label": .string(source.text),
                        "data": .object([
                            "signature": .string("@_exported import \(source)"),
                            "contract": .object([
                                "declaration": "re-export", "term": "re-export", "visibility": "public",
                                "source": .string(source.text),
                            ]),
                        ]),
                        "confidence": "authoritative",
                    ]))
                database.relationships.append(Rust.relationship("contains", "swift:\(module)", id))
            }
        }
    }
}

extension String {
    /// This string without any leading `prefix`es, as Rust's `trim_start_matches`.
    func strippingPrefixes(_ prefix: String) -> String {
        var text = self
        while let shorter = text.strippingPrefix(prefix), !prefix.isEmpty {
            text = shorter
        }
        return text
    }

    /// This string without any trailing `suffix`es, as Rust's `trim_end_matches`.
    func strippingSuffixes(_ suffix: String) -> String {
        var text = self
        while let shorter = text.strippingSuffix(suffix), !suffix.isEmpty {
            text = shorter
        }
        return text
    }
}

extension SwiftAPI {
    /// What stages share: the revision they read, its symbol graphs, the modules to read and where their sources are, and
    /// the entities, relationships and metadata they draw.
    public struct Database {
        /// The extractor's request: the revision's files and the definition's inputs.
        public let request: Request
        /// The symbol graphs, one per module (and per extended module), by ``SwiftAPI/stageGraphs``.
        public var graphs: [JSONValue] = []
        /// The modules whose declarations are the API, by ``SwiftAPI/stageGraphs``, in order.
        public var modules: [String] = []
        /// Where the package's source files are, for evidence, by ``SwiftAPI/stageGraphs``.
        public var sources = Sources()
        /// The package's directory, relative to the repository (`inputs.packagePath`; `"."` for its root), by
        /// ``SwiftAPI/stageGraphs``: the project's files outside it are none of the package's.
        public var package = "."
        /// The extraction's entities, by ``SwiftAPI/stageDeclarations``.
        public var entities: [JSONValue] = []
        /// The extraction's relationships, by ``SwiftAPI/stageDeclarations``.
        public var relationships: [JSONValue] = []
        /// More metadata of the extraction, beside its ecosystem.
        public var metadata = JSONObject()
        /// Runs a tool for the graphs stage and returns its stdout, its stderr written to the run's log: in the runner's
        /// supervision, unless a test stands in for it.
        var tools: (ToolCommand) throws -> String
        /// Writes a line to the run's log.
        var log: (String) -> Void = { Extractor.log($0) }
        /// The `PATH` the package's commands find their `swift` on, when a bridge that confines the program's own gives
        /// it (`PROJECTIONS_SWIFT_TOOL_PATH`, only with trust): the extractor's absolute directories. Otherwise they inherit the
        /// program's.
        var toolPath: String? = ProcessInfo.processInfo.environment["PROJECTIONS_SWIFT_TOOL_PATH"]

        /// What stages start from for the revision `request` examines.
        public init(request: Request) {
            self.request = request
            tools = { command in
                let output = try request.run(command)
                // What a tool that succeeds writes to stderr, such as the compiler's and the manifest's warnings.
                let written = output.standardError
                if !written.isEmpty {
                    Extractor.log(written.hasSuffix("\n") ? String(written.dropLast()) : written)
                }
                return output.standardOutput
            }
        }
    }
}
