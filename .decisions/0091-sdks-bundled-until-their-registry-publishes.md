---
id: '0091'
title: "Interim: the CLI bundles each extractor SDK for custom extractors until its registry or mirror publishes it"
status: accepted
date: 2026-12-26
kind: decision
supersedes: []
superseded_by: []
keywords:
  - interim
  - bundled
  - bundle
  - Java
  - Java SDK
  - Java extractor SDK
  - extractor SDK
  - SDKs
  - registry
  - mirror
  - Maven Central
  - PyPI
  - Python SDK
  - PYTHONPATH
  - Swift SDK
  - jar
  - projections-extractor
  - class path
  - classpath
  - CLASSPATH
  - starter
  - Extract.java
  - init --language java
  - source launcher
  - helpers/java-sdk
  - PROJECTIONS_SWIFT_SDK
  - SwiftPM
  - swift run
  - projections-swift
  - init --language swift
  - helpers/swift-sdk
paths:
  - "packages/cli/src/java.rs"
  - "packages/cli/src/python.rs"
  - "packages/cli/templates/Extract.java"
  - "packages/extractors/sdk-java/scripts/publish.mjs"
  - "packages/cli/build.rs"
  - "packages/cli/src/swift.rs"
  - "packages/cli/templates/swift/**"
links:
  - "https://github.com/githubnext/projections/pull/1806"
  - ".decisions/0058-java-sdk-jdk-alone.md"
  - ".decisions/0060-java-sdk-native-reads-from-java-22.md"
  - ".decisions/0102-built-ins-bundled-until-their-package-publishes.md"
  - ".decisions/0040-no-surprise-network-use.md"
  - docs/design/proposals/extractor-sdks.md
  - ".decisions/0090-swift-sdk-foundation-alone.md"
  - docs/maintainers/swift-mirror.md
---

# Interim: the CLI bundles each extractor SDK for custom extractors until its registry or mirror publishes it

## Decision

Until an extractor SDK publishes to its ecosystem's registry (or, for Swift, a
package mirror), the CLI bundles that SDK and the runner gives it to a custom
extractor in that language, as the language finds a dependency: a team's
repository holds only its own source, never a copy of the SDK. A starter
(`init --language`) is written to use the bundled SDK, and moves to an ordinary
dependency on the registry's package once it publishes; then the CLI stops
bundling it. A copy of the SDK the extractor's own environment provides always
comes first.

This record covers each such SDK; one added later adds its own section below.

### Java

Until the Java extractor SDK
(`com.githubnext.projections:projections-extractor`) publishes to Maven Central,
the CLI embeds its jar (`helpers/java-sdk`, packed by
`packages/extractors/sdk-java/scripts/publish.mjs`), and the runner puts it on
the class path of a custom extractor whose command starts with the bare name
`java`: last on the class path the command names (`-cp`, `-classpath`,
`--class-path`; the last, if several), else after the `CLASSPATH` its
environment passes (in a container, else the one its image sets), or the current
directory that `java` searches without one, in a `-cp` of its own. A command
that runs a jar (`-jar`) or a module (`-m`), or reads its class path from an
argument file (`-cp @file`), or whose launcher options from `JDK_JAVA_OPTIONS`
name a class path, runs as written; the runner leaves an argument file and what
follows it as written.

`projections init --language java` writes only the team's own source: one
`Extract.java` that Java's source launcher runs (Java 17 or newer, no build
step), with nothing of the SDK in the repository.

### Swift

Until the Swift extractor SDK's mirror repository,
`githubnext/projections-swift`, publishes it
([the Swift mirror](../docs/maintainers/swift-mirror.md)), the CLI embeds the
SDK's manifest and the targets it declares (`helpers/swift-sdk`; a source build
copies its checkout's), unpacked into the per-user cache in a directory named
`projections-swift`, the package identity the mirror's URL gives it. SwiftPM
finds a dependency only through the manifest that declares one, so for a custom
extractor whose command is the bare name `swift` with the subcommand `run`, the
runner names that directory in `PROJECTIONS_SWIFT_SDK`, and the starter's
`Package.swift` depends on it by path when it's set
(`.package(name: "projections-swift", path:)`, named so that a directory of any
name serves, read from `Context.environment`), else on the mirror by URL at the
CLI's version (`.package(url:exact:)`). SwiftPM would otherwise build into the
package's `.build`, inside the examined repository, so the runner also names a
build directory in the projection's extractor cache (`--scratch-path`), unless
the command names one or skips the build. An SDK the extractor's environment
names in `PROJECTIONS_SWIFT_SDK` (a granted variable, or one its container image
sets) comes first, and gets the same build directory. In a container, the
bundled package is mounted read-only and the build goes to a tmpfs that may run
what it holds.

`projections init --language swift` writes only the team's own source: a
`Package.swift` and `Sources/Extract.swift`, which need Swift 6.4 or newer
([0090](0090-swift-sdk-foundation-alone.md)), with nothing of the SDK in the
repository. When the mirror publishes, the manifest's path branch goes, leaving
the URL dependency, and the CLI stops embedding the package.

### Python

Until `githubnext-projections` publishes to PyPI, the CLI embeds the
`projections` module (`packages/cli/python/projections`) and the runner puts it
on a custom extractor's `PYTHONPATH`, behind any `projections` its environment
installed, and records among the extraction's limitations that the bundled copy
ran. This record names that existing bundling as interim too.

## Why

- **Nothing to undo at the switch.** Committing the jar beside the starter, as
  #1806 first did, would leave a binary in every team's repository that outlives
  the interim: each would have to find and remove it when the starter moves to a
  Maven Central dependency. A jar the CLI bundles leaves with the CLI.
- **One rule for every SDK.** A custom Python or Node extractor already runs
  with the SDK the CLI bundles when nothing installed provides it; Java's class
  path is its search path, and each language that follows uses its own.
- **Release builds already have a JDK.** `spring-di`'s program
  ([0102](0102-built-ins-bundled-until-their-package-publishes.md)) needs one to
  build, so packing the SDK's jar adds no new tool to a release, only a newer
  JDK: the jar keeps classes for Java 22
  ([0060](0060-java-sdk-native-reads-from-java-22.md)), so it packs with JDK 22
  or newer.

## Implications

- A release build requires the jar (`PROJECTIONS_REQUIRE_HELPERS=1`). A source
  build needs no JDK: one without the jar, in its checkout or embedded, fails a
  Java extractor it would add the jar for with a message that names the fix.
- A copy of the SDK the extractor's own class path provides comes first, so a
  team that builds its extractor against a pinned SDK runs with that one.
- The bundled jar's version is the CLI's, so a comparison's two sides run with
  the same SDK, whatever revision supplied the definition.
- Each bundling stays thin and marked interim in code (for Java,
  `packages/cli/src/java.rs`, the CLI's `helpers/java-sdk` and `publish.mjs`'s
  `publishJavaSdk`; for Swift, `packages/cli/src/swift.rs` and the CLI's
  `helpers/swift-sdk`), so it can be deleted when its SDK publishes.
- A Swift starter built outside the runner (from Xcode, say) resolves the SDK
  from the mirror, so it builds that way only once the mirror publishes. Until
  then, the runner's build works, as does setting `PROJECTIONS_SWIFT_SDK` to a
  copy of the SDK.

## Rejected alternatives

- Committing the SDK beside the starter (Java's jar in `lib/`): every team keeps
  a copy in its repository that it must remove after the interim, and a
  repository that ignores `*.jar` or `lib/` drops it silently.
- A record per SDK: the rule and its end are the same for each, so one record
  keeps them from drifting apart.
- Having `init` download the jar from the release: `init` makes no network
  requests ([0040](0040-no-surprise-network-use.md)), and the jar would still be
  committed.
- Setting `CLASSPATH` instead of a class path option: it leaks into every JVM
  the extractor starts, such as the project's own Gradle or Maven, and a class
  path option on the command replaces it anyway.
