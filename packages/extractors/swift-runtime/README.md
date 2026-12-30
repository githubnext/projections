---
description: "Interim: the bridge from a Rust built-in to its Swift extractor, until the Swift built-ins publish from their mirror"
---

# Swift runtime

`projections-extractor-swift-runtime` builds and runs the Swift built-ins'
programs. It registers no extractor itself. It is interim
([0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)):
it is deleted when the Swift built-ins publish from their mirror repository and
move out of the CLI.

The Swift built-in is `swift-public-api`. Its program is an executable product
of its library's SwiftPM package, [`swift-api`](../swift-api/README.md), that
runs the library's default composition as a team's own extractor runs it. Its
Rust crate describes it and runs the program with `run`:

```rust
const PROGRAM: Program = Program {
    id: "swift-public-api",
    schema: "api/v0",
    validate,
};

projections_extractor_swift_runtime::run(cx, &PROGRAM)
```

`run` builds the program with the machine's Swift
(`swift build -c release --product <id>`), with the Swift extractor SDK's
directory in `PROJECTIONS_SWIFT_SDK`, as a custom Swift extractor's package
finds the SDK
([0091](../../../.decisions/0091-sdks-bundled-until-their-registry-publishes.md)).
The build runs in the extractor's base environment, without the definition's
grants but with the machine's `SDKROOT` (which Swift's Windows installer sets,
and the runner passes to the built-in from its own environment), when it names a
directory outside the repository, into a build directory of its own: in the
per-user cache beside the helpers (`swift-builds/<helpers>-<toolchain>`), or in
a source checkout under `target/swift-built-ins`; with a helper directory
`PROJECTIONS_COLLECTOR_ASSETS` names, which is in no cache, in the run's own
temporary directory. It is kept across runs, so only the first run on a machine
(about a minute) builds; later ones only check the build is current. The version
probe, the build and the program each run with a `PATH` of the machine Swift's
directory and the absolute directories outside the repository alone (with
`NoDefaultCurrentDirectoryInExePath` set), so nothing the repository holds is
found by name, or loads as a DLL on Windows; on Windows the `swift` found is
`swift.exe`, the file that runs. Only with `--trust`, the program also gets the
absolute directories of the extractor's `PATH` (no relative or empty entry) in
`PROJECTIONS_SWIFT_TOOL_PATH`, and its `swift package` commands, which run the
project's code, find `swift` on them, with `NoDefaultCurrentDirectoryInExePath`
set, so they use the toolchain the repository selects, as the Rust extractor
did. The build directories are private (mode 700 on Unix, owned by the current
user, never a link), since the program built there runs without `--trust`. While
it builds and runs the program it holds a shared lock on `swift-builds/.lock`,
and `projections cache prune` (`prune`) removes an older CLI's build directories
only once it holds the lock exclusively. Then it runs the program with the
request on stdin and the revision's files listed for it, in the extractor's
environment with the definition's grants, as any extractor runs. Its warnings
are the extractor's, a failure it reports is the extractor's failure, in its
words, and its extraction is read again here, so its numbers are written as a
Rust built-in writes them, and checked against its schema and `validate`.

## Requirements

- Swift 6.4 or newer on `PATH`, outside the examined repository: the first
  `swift` there builds and runs the program
  ([the Swift SDK](../sdk-swift/README.md#why-it-is-built-this-way)). One the
  repository holds or links to is passed over, since the repository controls
  what it runs. Nothing is installed.
- Nothing else. A distribution of Projections ships the SDK's package
  (`helpers/swift-sdk`) and the built-ins' package (`helpers/swift-extractors`);
  a source checkout builds them from `packages/extractors/sdk-swift` and
  `packages/extractors/swift-api`. They depend on Foundation alone, so the build
  fetches nothing.

What a library runs in the project, such as `swift-public-api`'s
`swift package dump-symbol-graph`, it runs through the SDK's tool runner, behind
`--trust`.

Building first-party code with the built-in's own runtime isn't a program the
built-in starts for its input, so reading saved symbol graphs needs no
`--trust`. On Windows the Swift SDK can't read a checkout without following
links ([the Swift SDK](../sdk-swift/README.md#why-it-is-built-this-way)), so
`swift-public-api` declares Windows in the catalog's `LINK_FREE`, and the runner
gives it a copy with no links in it there
([0072](../../../.decisions/0072-runner-gives-a-link-free-copy.md)).

## Why it builds the program

SwiftPM builds packages from source, and a Swift executable links the Swift
runtime of the toolchain that built it, which on Windows must be the machine's.
So there is no one prebuilt program that runs everywhere, as a jar or a .NET
assembly is, and shipping one per platform would need a Swift toolchain for each
target the release builds. The machine's Swift builds it once and the build is
reused. `swift run` on every extraction would check and link the build each time
and print SwiftPM's progress where the extraction is read.

## Tests

`cargo test -p projections-extractor-swift-runtime` reads the version
`swift --version` says. `swift-public-api`'s tests run its program through this
bridge when Swift 6.4 or newer is on `PATH`.
