---
id: '0102'
title: "Interim: the CLI bundles a built-in written in its ecosystem's language until its library publishes"
status: accepted
date: 2026-12-28
kind: decision
supersedes: ['0036', '0061', '0063']
superseded_by: []
keywords:
  - interim
  - exception
  - bundled
  - bundle
  - bridge
  - Rust crate
  - program
  - prebuilt program
  - helper
  - registry
  - publish
  - deprecated
  - deprecation
  - move out
  - .NET
  - NuGet
  - efcore-schema
  - dotnet-di
  - dotnet-public-api
  - Python
  - PyPI
  - django-schema
  - django-migrations
  - python-public-api
  - projections_django
  - projections_python
  - Java
  - Maven Central
  - spring-di
  - JDK
  - machine runtime
paths:
  - "packages/extractors/dotnet-support/**"
  - "packages/extractors/python-support/**"
  - "packages/extractors/java-support/**"
  - "packages/extractors/efcore-schema/**"
  - "packages/extractors/dotnet-di/**"
  - "packages/extractors/dotnet-public-api/**"
  - "packages/extractors/django-schema/**"
  - "packages/extractors/django-migrations/**"
  - "packages/extractors/python-public-api/**"
  - "packages/extractors/spring-di/**"
  - "packages/extractors/sdk-dotnet/**"
  - "packages/extractors/sdk-python/**"
  - "packages/extractors/sdk-java/cmd/**"
  - "packages/extractors/sdk-java/scripts/publish.mjs"
  - "packages/cli/build.rs"
links:
  - ".decisions/0030-bundled-extractors.md"
  - ".decisions/0018-integrations-as-extractors.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - ".decisions/0098-programs-need-trust-per-input.md"
  - ".decisions/0091-sdks-bundled-until-their-registry-publishes.md"
  - ".decisions/0058-java-sdk-jdk-alone.md"
  - docs/design/proposals/extractor-sdks.md
---

# Interim: the CLI bundles a built-in written in its ecosystem's language until its library publishes

## Decision

A built-in written in its ecosystem's language
([0092](0092-built-ins-may-require-ecosystem-runtimes.md)) ships inside the CLI
until its library publishes to that ecosystem's registry or mirror. This is an
exception to [0030](0030-bundled-extractors.md), which bundles only
language-neutral formats. The CLI embeds the built-in's program, its SDK and its
library. The built-in's Rust crate describes it, checks what it can without the
runtime (its inputs, a snapshot), and runs the program with the ecosystem's
runtime on the machine, never one the examined repository holds. The program
uses the toolchain the repository selects only to run the repository's code,
which needs `--trust` ([0098](0098-programs-need-trust-per-input.md)).

When the library publishes, the built-in moves out as a package a team
references from a program of its own
([0018](0018-integrations-as-extractors.md)). Its built-in name keeps working,
deprecated, for one minor release, with a warning that names the package, and is
removed in the next. The bridge that ran it is deleted with the name.

## Why

Publishing to a registry needs setup outside the repository, so a library can be
ready before its registry is. Moving a built-in into its ecosystem's language
behind the same definition, with byte-identical output, lets its library and
public stages ship without anyone changing a definition twice. One rule for
every ecosystem keeps the bridges alike, so each can be deleted the same way.

## Implications

- Each ecosystem's built-ins, library, registry, runtime and embedded location:

  | Ecosystem | Built-ins                                                 | Library (namespace)                                                                                            | Registry      | Runtime                                                                                            | Embedded as                                       |
  | --------- | --------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- | ------------- | -------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
  | .NET      | `efcore-schema`, `dotnet-di`, `dotnet-public-api`         | `GitHubNext.Projections.Extractors.EfCore`, `.DotnetServices`, `.PublicApi`                                    | NuGet.org     | the machine's `dotnet`, with the .NET SDK 8.0.100 or newer the repository's `global.json` selects  | `helpers/dotnet-programs`                         |
  | Python    | `django-schema`, `django-migrations`, `python-public-api` | `githubnext-projections-django` (`projections_django`), `githubnext-projections-python` (`projections_python`) | PyPI          | Python 3.9 or newer: the first of `python3`, `python` and `py -3` on `PATH` outside the repository | `helpers/python-sdk`, `helpers/python-extractors` |
  | Java      | `spring-di`                                               | `com.githubnext.projections:projections-spring` (`com.githubnext.projections.extractors.spring`)               | Maven Central | the repository's JDK 17 or newer (`JAVA_HOME`, else `java` on `PATH`), behind `--trust`            | `helpers/java-programs`                           |

- A pull request that moves an ecosystem's built-in edits that ecosystem's row,
  or adds one.
- Each bridge stays thin and is marked interim in code (`dotnet-support`'s
  `program`, `python-support`'s `run`, `java-support`'s `program`, each crate's
  call to it, and the CLI's embedded helpers), so it can be deleted at the
  switch.
- A Rust duplicate of a built-in's library is removed in the release that ships
  the built-in in its ecosystem's language. What `projections explore` and
  `doctor` decide before any program runs stays in Rust, with a test that runs
  it beside the library's copy over the same inputs, so the two never drift.
- Each SDK's own idioms are in its record, such as
  [0058](0058-java-sdk-jdk-alone.md) for Java. How the CLI bundles each SDK for
  a team's custom extractors is
  [0091](0091-sdks-bundled-until-their-registry-publishes.md).

## Rejected alternatives

- Moving a built-in out before its library publishes: every team would change
  its definition before the package exists.
- Running the program with a runtime the repository holds or names, such as a
  virtual environment's Python: the repository controls what that runs, and it
  may be older than the SDK supports. The program runs the repository's
  toolchain only for the repository's own code, behind `--trust`.
- A record per ecosystem: the rule is the same for each, and seven copies drift.
