---
id: '0087'
title: "Interim: the CLI bundles the Java extractor SDK's jar for custom Java extractors, until it publishes to Maven Central"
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
  - Maven Central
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
paths:
  - "packages/cli/src/java.rs"
  - "packages/cli/templates/Extract.java"
  - "packages/extractors/sdk-java/scripts/publish.mjs"
  - "packages/cli/build.rs"
links:
  - "https://github.com/githubnext/projections/pull/1806"
  - ".decisions/0058-java-sdk-jdk-alone.md"
  - ".decisions/0060-java-sdk-native-reads-from-java-22.md"
  - ".decisions/0063-java-extractors-bundled-until-maven-central.md"
  - ".decisions/0040-no-surprise-network-use.md"
  - docs/design/proposals/extractor-sdks.md
---

# Interim: the CLI bundles the Java extractor SDK's jar for custom Java extractors, until it publishes to Maven Central

## Decision

Until the Java extractor SDK
(`com.githubnext.projections:projections-extractor`) publishes to Maven Central,
the CLI embeds its jar (`helpers/java-sdk`, packed by
`packages/extractors/sdk-java/scripts/publish.mjs`), and the runner puts it on
the class path of a custom extractor whose command starts with the bare name
`java`: last on the class path the command names (`-cp`, `-classpath`,
`--class-path`), else after the `CLASSPATH` its environment passes, in a `-cp`
of its own. A command that runs a jar (`-jar`) or a module (`-m`) runs as
written. The Python and Node SDKs are already bundled for custom extractors the
same way.

`projections init --language java` writes only the team's own source: one
`Extract.java` that Java's source launcher runs (Java 17 or newer, no build
step), with nothing of the SDK in the repository.

This ends when the SDK publishes to Maven Central: the starter then declares the
SDK as an ordinary Maven dependency of the team's build, the CLI stops embedding
the jar, and the runner stops adding it.

## Why

- **Nothing to undo at the switch.** Committing the jar beside the starter, as
  #1806 first did, would leave a binary in every team's repository that outlives
  the interim: each would have to find and remove it when the starter moves to a
  Maven Central dependency. A jar the CLI bundles leaves with the CLI.
- **The same as the other SDKs.** A custom Python or Node extractor already runs
  with the SDK the CLI bundles when nothing installed provides it; Java's class
  path is its search path.
- **Release builds already have a JDK.** `spring-di`'s program
  ([0063](0063-java-extractors-bundled-until-maven-central.md)) needs one to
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
- The bridge stays thin and marked interim in code (`packages/cli/src/java.rs`,
  the CLI's `helpers/java-sdk`, `publish.mjs`'s `publishJavaSdk`), so it can be
  deleted at the switch.

## Rejected alternatives

- Committing the jar beside the starter (`lib/`): every team keeps a binary in
  its repository that it must remove after the interim, and a repository that
  ignores `*.jar` or `lib/` drops it silently.
- Having `init` download the jar from the release: `init` makes no network
  requests ([0040](0040-no-surprise-network-use.md)), and the jar would still be
  committed.
- Setting `CLASSPATH` instead of a class path option: it leaks into every JVM
  the extractor starts, such as the project's own Gradle or Maven, and a class
  path option on the command replaces it anyway.
