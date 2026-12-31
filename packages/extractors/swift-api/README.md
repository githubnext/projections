---
description: "The core of swift-public-api, a Swift package, public so a team composes its own API conventions on top"
---

# Swift API

`ProjectionsSwiftAPI` is the core of the
[`swift-public-api`](../swift-public-api/README.md) built-in, public so a team
can encode its own API conventions on top of it rather than fork it. It is a
SwiftPM package, `projections-swift-api`, depending on the
[Swift extractor SDK](../sdk-swift/README.md) and Foundation alone, for Swift
6.4 or newer. Its executable product `swift-public-api` is the built-in, the
library's default composition:

```swift
import ProjectionsSwiftAPI

SwiftAPI.run(SwiftAPI.defaults)
```

An extension is a custom extractor in Swift: the same composition with stages of
its own, run as an extractor process by `SwiftAPI.run`:

```swift
SwiftAPI.run { try SwiftAPI.defaults($0).before(SwiftAPI.stageDeclarations, underscored) }
```

Until the package publishes from its mirror repository
(`githubnext/projections-swift-api`), the CLI ships it and builds the built-in's
program with the machine's Swift
([0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md));
a team's extractor depends on it by path, from a checkout of this repository at
the release of the Projections that runs it. The package depends on the SDK by
the path `PROJECTIONS_SWIFT_SDK` names when it is set (else `../sdk-swift`), as
a custom Swift extractor's starter does
([0091](../../../.decisions/0091-sdks-bundled-until-their-registry-publishes.md)).
Its public names live in the caseless enum `SwiftAPI` (`SwiftAPI.defaults`,
`SwiftAPI.stageDeclarations`, `SwiftAPI.Database`). Its library is Swift alone,
with no Rust copy: `swift-support` keeps only the Swift readers the other Swift
built-ins (`swift-packages`, `swift-package-dependencies`, the Xcode built-ins)
use.

## The core

- The symbol graphs are the compiler's own JSON (`*.symbols.json`, format 0.x),
  one per module and one per module it extends: each symbol with its identifier,
  path, names, declaration fragments, access level and location, and the
  relationships between them (`memberOf`, `conformsTo`, `inheritsFrom`,
  `defaultImplementationOf`, ...). The library keeps them as the SDK's
  `JSONValue`s, as the compiler wrote them.
- The declarations stage converts the public symbols of the modules read into
  `api/v0`: a module entity each, and a declaration for each symbol, contained
  by its module or the type it is a member of, with the
  [contract facts](../../../docs/reference/schemas/api.md#contract). `Sources`
  says where the package's files are, for evidence.
- `SwiftAPI.retainSymbols(&graphs, keep)` leaves out the symbols `keep` rejects,
  in any graph, and what can't be part of the API without them (their members,
  extensions and requirements, and the default implementations of a rejected
  requirement, which would otherwise stand in its place), with every
  relationship from or to them. A stage leaves declarations out of the API with
  it. `SwiftAPI.declaredName(symbol)` is the name a symbol declares, its path's
  last component: a symbol's title can be qualified (`Box.Element`).
- `SwiftAPI.declaringModule(symbol)` is the module that declares a symbol, read
  from its precise identifier as Swift demangles it: the module of the innermost
  extension it's in (`Facade` in
  `s:20FoundationNetworking10URLSessionC6FacadeE…`, word substitutions and
  Punycode identifiers included, and a constrained extension's module before its
  generic signature), else the module the identifier starts in; none when the
  identifier doesn't say (C and Objective-C declarations, extension blocks of
  conformances alone, an identifier Swift's demangler wouldn't read).
- `SwiftAPI.leaveOutReexported(&graphs, package:located:)` leaves out the
  symbols declared outside the `package`'s modules (where the identifier doesn't
  say, those at a location `located` doesn't accept), keeping members of the
  package's own whose identifiers don't name another module. It moves the
  package's members and conformances of the types it leaves out to extension
  blocks and returns the modules each module re-exports from outside the
  package, a `(module, sources)` record for each, in the byte order of its name.
  The re-exports stage runs it with the project's files; a team that wants the
  re-exported declarations as the package's drops the stage
  (`without(SwiftAPI.stageReexports)`).

Strings compare, hash and sort by their UTF-8 bytes throughout, never by Swift's
canonical equivalence, so IDs and their order are what the Engine sees.

## Stages

A `Stage<SwiftAPI.Database>` is a named step over the database stages share: the
extractor's `request`, the symbol `graphs`, the `modules` whose declarations are
the API, the `sources`, and the `entities`, `relationships` and more `metadata`.
`SwiftAPI.defaults(options)` is, in order:

| Stage                           | What it does                                                                                                          |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `swift-public-api/graphs`       | Reads `inputs.symbolGraphPath`'s graphs, or runs `swift package dump-symbol-graph` (with trust); chooses the modules. |
| `swift-public-api/re-exports`   | Leaves out what the modules re-export from outside the package, a `re-export` declaration each.                       |
| `swift-public-api/declarations` | Converts the modules' public symbols into declarations with their contract facts.                                     |

Each stage has a factory that makes it:
`SwiftAPI.graphs(package:graphs:modules:)`, `SwiftAPI.reexports()` and
`SwiftAPI.declarations()`. `SwiftAPI.defaults` builds the pipeline from them,
giving the graphs stage its part of `Options`, the package's directory
(`package`), where the symbol graphs come from (`graphs`, a `Graphs`: imported,
or dumped with a Swift executable and scratch directory) and the modules
(`modules`), which `Options(definition:)` reads once from the definition's
inputs; no stage reads the inputs while it runs. The graphs stage checks them as
the inputs are.

Compose with the SDK's `Pipeline`: `before`, `after`, `replacing(_:with:)` and
`without`, by stage name. A composition that names a stage it doesn't have, or
has two stages with one name, fails, naming the stages it has. Leave symbols out
of the API, or change them, before `declarations`; annotate the declarations
after it. A revision without the package (or the graphs) has no graphs, and its
extraction is absent.

## Extending

Swift has no access level between `public` and `package` for code its clients
shouldn't use, so packages mark such declarations by convention: a leading
underscore, as the standard library does. The built-in shows them as API. This
stage leaves them out, with every relationship to them:

```swift
import ProjectionsExtractor
import ProjectionsSwiftAPI

let underscored = Stage<SwiftAPI.Database>("underscored") { database in
    SwiftAPI.retainSymbols(&database.graphs) { !SwiftAPI.declaredName($0).hasPrefix("_") }
}

SwiftAPI.run { try SwiftAPI.defaults($0).before(SwiftAPI.stageDeclarations, underscored) }
```

[`ExtendTests.swift`](Tests/ProjectionsSwiftAPITests/ExtendTests.swift) is the
built-in's extension conformance test: it composes this stage on top of the
default and checks that the extraction is the built-in's without the underscored
declaration and what refers to it.

## Tests

```sh
swift test
```

The tests read [`swift-public-api`](../swift-public-api/README.md#tests)'
fixtures. `OutputTests` pins the extraction (or failure) the built-in writes for
each fixture and input in its `tests/fixtures/goldens`, byte for byte as Rust's
`serde_json` writes them, members in byte order of their names: the goldens the
Rust built-in wrote before it moved to Swift. `ExtractionTests` imports the
fixtures' graphs, compares `after` with `after.expected.json` and each package
with its `package.expected.json`, and stands in for `swift` to check the
commands the graphs stage runs, a dump that fails after writing the graphs, and
a failed build's report. Regenerate the golden files with
`PROJECTIONS_UPDATE_GOLDEN=1 swift test`.
