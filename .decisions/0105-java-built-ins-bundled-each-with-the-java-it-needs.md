---
id: '0105'
title: "Interim: the CLI bundles the Java built-ins until they publish to Maven Central, each run with the Java it needs"
status: accepted
date: 2026-12-28
kind: decision
supersedes: ['0063']
superseded_by: []
keywords:
  - interim
  - exception
  - bundled
  - bundle
  - Java
  - Maven Central
  - spring-di
  - jpa-schema
  - prebuilt program
  - java-support
  - bridge
  - Rust crate
  - JDK
  - JRE
  - machine's Java
  - repository's JDK
  - run_machine_program
  - trust
paths:
  - "packages/extractors/java-support/**"
  - "packages/extractors/spring-di/**"
  - "packages/extractors/jpa-schema/**"
  - "packages/extractors/sdk-java/cmd/**"
  - "packages/extractors/sdk-java/scripts/publish.mjs"
  - "packages/cli/build.rs"
links:
  - ".decisions/0063-java-extractors-bundled-until-maven-central.md"
  - ".decisions/0036-dotnet-extractors-bundled-until-nuget.md"
  - ".decisions/0030-bundled-extractors.md"
  - ".decisions/0018-integrations-as-extractors.md"
  - ".decisions/0058-java-sdk-jdk-alone.md"
  - ".decisions/0072-runner-gives-a-link-free-copy.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - ".decisions/0098-programs-need-trust-per-input.md"
---

# Interim: the CLI bundles the Java built-ins until they publish to Maven Central, each run with the Java it needs

## Decision

Until the Java extractors' artifacts publish to Maven Central, the CLI keeps
shipping `spring-di` and `jpa-schema` in Java: each one's Rust crate only
describes it, checks what it can without Java (its inputs, a snapshot) and runs
its prebuilt Java program, a jar the CLI embeds (`helpers/java-programs`). A
built-in that runs the repository's code (`spring-di`) runs its program with the
repository's own JDK, once it has required `--trust`. A built-in that only reads
files (`jpa-schema`) runs its program with the machine's Java, the first `java`
on `PATH` outside the repository, without trust, as the Go and Python built-ins
that only read files run theirs. As for .NET
([0036](0036-dotnet-extractors-bundled-until-nuget.md)), this is a temporary
exception to [0030](0030-bundled-extractors.md). It ends when the artifacts
publish to Maven Central: then the extractors move out as artifacts a team
depends on ([0018](0018-integrations-as-extractors.md)), and the bridge is
deleted.

This supersedes [0063](0063-java-extractors-bundled-until-maven-central.md),
which said running them needs nothing new because `spring-di` already needed a
JDK and `--trust`. `jpa-schema` needed neither.

## Why

- Maven Central publishing waits on approval; until then the SDK ships as a
  release's Maven repository. Moving the extractors to Java now, behind the same
  definitions and with byte-identical output, lets their Java libraries and
  public stages ship without changing anyone's definition twice.
- Which Java runs a program follows from what the program runs, not from the
  language: running the repository's code means the repository's JDK and trust
  ([0016](0016-like-a-test-runner.md)); reading files means neither
  ([0098](0098-programs-need-trust-per-input.md)), and the runtime is the
  machine's ([0092](0092-built-ins-may-require-ecosystem-runtimes.md)).

## Implications

- The Rust-to-Java bridge stays thin and is marked interim in code (the
  `java-support` crate's `program` and `run_machine_program`, each crate's call
  to one, the CLI's `helpers/java-programs`), so it can be deleted at the
  switch.
- Each Rust Java-extractor crate's library is removed in the release its Java
  extractor ships: `spring-beans` with `spring-di`'s, `jpa` with `jpa-schema`'s.
- Running `spring-di` needs nothing new: it already needed a JDK and `--trust`.
  Running `jpa-schema` from source needs Java 17 or newer (a JDK or a JRE) on
  `PATH`, which it didn't need before; it still needs no `--trust`, and a
  snapshot needs no Java. Its pages and the release's behavior changes say so.
- On macOS and Windows the runner gives `jpa-schema`'s program a copy with no
  links in it, as the catalog declares
  ([0072](0072-runner-gives-a-link-free-copy.md)), since the machine's Java may
  be 17 to 21.
- Building Projections with them needs a JDK 17 or newer: the release build has
  one, and a source build without one warns and leaves the programs out, which
  each extractor then reports.

## Rejected alternatives

- Moving them out as artifacts now: there's no registry to publish them to yet,
  and every team would change its definitions before the artifacts exist.
- Compiling the extractor at extraction time from sources the CLI ships, as the
  Spring helper is: the SDK and library would compile on every run, with the
  repository's JDK, for no gain over a prebuilt jar that a Java runs.
- Running `jpa-schema`'s program with the repository's JDK (`JAVA_HOME`, as the
  project's build finds it): a JDK the repository names is the repository's to
  control, so running it would need `--trust`, which reading files never needs.
