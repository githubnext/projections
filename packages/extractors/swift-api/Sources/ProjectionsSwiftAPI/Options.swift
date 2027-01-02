import ProjectionsExtractor

/// Where the symbol graphs come from.
public enum Graphs: Hashable, Sendable {
    /// `inputs.symbolGraphPath` as written: a directory of symbol graphs the revision holds.
    case imported(String)
    /// `swift package dump-symbol-graph` for the package, run with trust: the Swift executable `inputs.swiftPath`
    /// (default `swift`), building in `inputs.scratchPath` (relative to the package), else a private directory.
    case dumped(swift: String, scratch: String?)
}

/// The built-in's inputs, read once from the definition into what a composition is built from: the part
/// ``SwiftAPI/graphs(package:graphs:modules:)`` takes. The default dumps the graphs of the package at the repository's
/// root and reads its library products' modules.
public struct Options: Hashable, Sendable {
    /// `inputs.packagePath` as written: the package's directory, relative to the repository; `"."` for its root.
    public var package: String
    /// Where the symbol graphs come from.
    public var graphs: Graphs
    /// `inputs.modules`: the modules whose declarations are the API; nil reads the imported graphs' modules, or the
    /// package's library products' targets.
    public var modules: [String]?

    /// The options of `package`, `graphs` and `modules`: by default, the built-in's defaults.
    public init(package: String = ".", graphs: Graphs = .dumped(swift: "swift", scratch: nil), modules: [String]? = nil)
    {
        self.package = package
        self.graphs = graphs
        self.modules = modules
    }

    /// The built-in's inputs, read from `definition`, failing as the built-in does on an invalid one:
    /// `inputs.packagePath`, `inputs.symbolGraphPath`, `inputs.modules`, then, without imported graphs,
    /// `inputs.swiftPath` and `inputs.scratchPath`.
    ///
    /// - Throws: ``ExtractorFailure`` for an input that isn't what it must be.
    public init(definition: JSONObject) throws {
        let inputs = definition["inputs"]?.objectValue ?? [:]
        let imported = inputs.contains("symbolGraphPath")
        let package = try Options.invalid(Options.packagePath) { try Options.input(inputs, "packagePath", ".") }
        let symbolGraphs =
            imported
            ? try Options.invalid(Options.symbolGraphPath) { try Options.input(inputs, "symbolGraphPath", nil) } : nil
        let modules = try inputs["modules"].map { value in
            try Options.invalid(Options.modulesInput) { try Options.strings(value, "inputs.modules") }
        }
        let graphs: Graphs
        if let symbolGraphs {
            graphs = .imported(symbolGraphs)
        } else {
            let swift = try Options.invalid(Options.swiftPath) { try Options.input(inputs, "swiftPath", "swift") }
            let scratch =
                inputs.contains("scratchPath")
                ? try Options.invalid(Options.scratchPath) { try Options.input(inputs, "scratchPath", nil) } : nil
            graphs = .dumped(swift: swift, scratch: scratch)
        }
        self.init(package: package, graphs: graphs, modules: modules)
        try Options.check(package: package, graphs: graphs, modules: modules)
    }

    static let packagePath =
        "inputs.packagePath isn't a directory: set it to the package's directory, relative to the repository's root"
    static let symbolGraphPath =
        "inputs.symbolGraphPath isn't a directory: set it to the directory holding the *.symbols.json symbol graphs, or leave it out"
    static let modulesInput =
        "inputs.modules isn't a list of module names: set it to the modules whose declarations are the API"
    static let swiftPath =
        "inputs.swiftPath isn't a program: set it to the Swift executable, or leave it out to run swift"
    static let scratchPath =
        "inputs.scratchPath isn't a directory: set it to a build directory, relative to the package, or leave it out"

    /// What `read` reads, or the failure for `summary`, its error the first error's message.
    private static func invalid<Value>(_ summary: String, _ read: () throws -> Value) throws -> Value {
        do {
            return try read()
        } catch {
            throw Extractor.fail(summary, first: Diagnostic("\(error)"))
        }
    }

    /// The input `name`, a nonempty string, else `fallback` when it is missing or null.
    private static func input(_ inputs: JSONObject, _ name: String, _ fallback: String?) throws -> String {
        if let value = inputs[name], !value.isNull {
            return try text(value, "inputs.\(name)")
        } else if let fallback {
            return fallback
        } else {
            throw InputError("inputs.\(name) must be a nonempty string")
        }
    }

    /// `value`, a string with something besides white space and no NUL.
    static func text(_ value: JSONValue, _ label: String) throws -> String {
        guard let text = value.stringValue else { throw InputError("\(label) must be a nonempty string") }
        guard !text.trimmed.isEmpty, !text.unicodeScalars.contains("\0") else {
            throw InputError("\(label) must be a nonempty string without NULs")
        }
        return text
    }

    /// `value`, an array of ``text(_:_:)``s.
    static func strings(_ value: JSONValue, _ label: String) throws -> [String] {
        guard let items = value.arrayValue else { throw InputError("\(label) must be an array") }
        return try items.map { try text($0, label) }
    }

    /// That the package, the graphs' source and the modules are what their inputs must be: each path, program and
    /// module a nonempty string without NULs. The graphs stage checks them so too.
    static func check(package: String, graphs: Graphs, modules: [String]?) throws {
        func nonempty(_ value: String, _ label: String, _ summary: String) throws {
            _ = try invalid(summary) { try text(.string(value), label) }
        }
        // A declared path separates its folders with `/` alone, on every system.
        func declared(_ value: String, _ summary: String) throws {
            try invalid(summary) { try RepositoryPaths.declared(value) }
        }
        try nonempty(package, "inputs.packagePath", packagePath)
        try declared(package, packagePath)
        if case .imported(let path) = graphs {
            try nonempty(path, "inputs.symbolGraphPath", symbolGraphPath)
            try declared(path, symbolGraphPath)
        }
        for module in modules ?? [] {
            try nonempty(module, "inputs.modules", modulesInput)
        }
        if case .dumped(let swift, let scratch) = graphs {
            try nonempty(swift, "inputs.swiftPath", swiftPath)
            if let scratch {
                try nonempty(scratch, "inputs.scratchPath", scratchPath)
            }
        }
    }
}

/// Why an input, or what a tool wrote, isn't what the extractor reads.
struct InputError: Error, CustomStringConvertible {
    let description: String

    init(_ description: String) {
        self.description = description
    }
}
