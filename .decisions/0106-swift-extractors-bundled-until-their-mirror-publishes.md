---
id: '0106'
title: "Interim: the CLI bundles the Swift built-ins, in Swift, until their package publishes from its mirror"
status: accepted
date: 2026-12-28
kind: decision
supersedes: []
superseded_by: []
keywords:
  - interim
  - exception
  - bundled
  - bundle
  - Swift
  - SwiftPM
  - mirror
  - swift-public-api
  - ProjectionsSwiftAPI
  - projections-swift-api
  - githubnext/projections-swift-api
  - program
  - bridge
  - Rust crate
  - swift-runtime
  - machine Swift
  - swift build
  - build directory
  - linkFree
  - link-free copy
paths:
  - "packages/extractors/swift-runtime/**"
  - "packages/extractors/swift-public-api/**"
  - "packages/extractors/swift-api/**"
  - "packages/cli/build.rs"
links:
  - ".decisions/0030-bundled-extractors.md"
  - ".decisions/0018-integrations-as-extractors.md"
  - ".decisions/0061-python-extractors-bundled-until-pypi.md"
  - ".decisions/0072-runner-gives-a-link-free-copy.md"
  - ".decisions/0090-swift-sdk-foundation-alone.md"
  - ".decisions/0091-sdks-bundled-until-their-registry-publishes.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - ".decisions/0098-programs-need-trust-per-input.md"
---

# Interim: the CLI bundles the Swift built-ins, in Swift, until their package publishes from its mirror

## Decision

Until the Swift built-ins' library publishes from its mirror repository
(`githubnext/projections-swift-api`), the CLI keeps shipping `swift-public-api`
in Swift: its Rust crate describes it and runs its program, the
`swift-public-api` executable of the library's SwiftPM package
(`packages/extractors/swift-api`). The CLI embeds that package's source beside
the Swift extractor SDK's (`helpers/swift-extractors`, `helpers/swift-sdk`), and
the bridge (`packages/extractors/swift-runtime`) builds the program with the
machine's Swift 6.4 or newer, in release mode, into a build directory of its own
in the per-user cache, kept across runs, then runs it. This is a temporary
exception to [0030](0030-bundled-extractors.md), as
[0061](0061-python-extractors-bundled-until-pypi.md) is for Python. It ends when
the package publishes from its mirror: then the built-in moves out as a package
a team depends on ([0018](0018-integrations-as-extractors.md)), and the bridge
is deleted.

The library is the SwiftPM package `projections-swift-api`, the module
`ProjectionsSwiftAPI`, whose names live in the caseless enum `SwiftAPI`
(`SwiftAPI.defaults`, `SwiftAPI.stageDeclarations`, `SwiftAPI.Database`). It
depends on the Swift extractor SDK and Foundation alone
([0090](0090-swift-sdk-foundation-alone.md)), by the path
`PROJECTIONS_SWIFT_SDK` names when it is set, as a custom Swift extractor's
starter does ([0091](0091-sdks-bundled-until-their-registry-publishes.md)).

## Why

There is no mirror for the Swift built-ins' library yet. Moving the extractor to
Swift now, behind the same definition and with byte-identical output, lets its
library and public stages ship without changing anyone's definition twice.
SwiftPM builds packages from source and a Swift executable is native, so unlike
a jar or a .NET assembly there is no one prebuilt program that runs everywhere:
the machine's Swift builds it once, and the build is reused.

## Implications

- The Rust-to-Swift bridge stays thin and is marked interim in code (the
  `swift-runtime` crate's `run`, the built-in's call to it, the CLI's
  `helpers/swift-extractors`), so it can be deleted at the switch.
- The program is built and run with the machine's `swift` on `PATH`, never one
  the examined repository holds or links to. Its build runs in the extractor's
  base environment, without the definition's grants, and fetches nothing: the
  package depends only on the SDK, by path. Building first-party code with the
  built-in's own runtime isn't a program the built-in starts for its input, so
  reading imported symbol graphs still needs no `--trust`; dumping them still
  does ([0092](0092-built-ins-may-require-ecosystem-runtimes.md),
  [0098](0098-programs-need-trust-per-input.md)).
- The first run on a machine, and the first after an upgrade of Projections or
  of Swift, builds the program (about a minute); later runs only check the build
  is current. A revision without the package, or without the graphs the
  definition names, is read in Rust and needs no Swift.
- The Swift SDK can't read a checkout without following links on Windows
  ([0090](0090-swift-sdk-foundation-alone.md)), so `swift-public-api` declares
  Windows in the catalog (`LINK_FREE`), and the runner gives it a copy with no
  links in it there ([0072](0072-runner-gives-a-link-free-copy.md)). Linux and
  macOS, and a commit read from Git objects, read the revision directly.
- A Swift built-in's library is Swift alone, with no Rust copy. `swift-support`
  keeps only the Swift readers the other Swift built-ins (`swift-packages`,
  `swift-package-dependencies`, the Xcode built-ins) use.

## Rejected alternatives

- Moving it out as a package now: there's no mirror to depend on yet, and every
  team would change its definition before the package exists.
- A prebuilt program in the CLI for each platform: a Swift executable links the
  Swift runtime of the toolchain that built it, which on Windows must be the
  machine's, and the release would need a Swift toolchain for every target it
  ships.
- `swift run` on every extraction: it checks and links the build each time, and
  prints SwiftPM's progress where the extraction is read.
