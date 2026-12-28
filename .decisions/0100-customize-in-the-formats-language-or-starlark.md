---
id: '0100'
title: A built-in is customized in its ecosystem's language, or with Starlark when its format has none
status: accepted
date: 2026-12-28
kind: decision
supersedes: []
superseded_by: []
keywords:
  - Starlark
  - starlark-rust
  - script
  - scripts
  - scripting
  - customize a built-in
  - customizing built-ins
  - customization
  - customisation
  - customize
  - customization language
  - house conventions
  - language-less
  - language-neutral
  - language-neutral formats
  - no programming language
  - format
  - formats
  - configuration formats
  - OpenAPI
  - openapi-spec
  - Kubernetes
  - Kubernetes YAML
  - kubernetes-resources
  - SQL DDL
  - code ecosystem
  - code ecosystems
  - ecosystem language
  - native SDK
  - language SDK
  - extractor SDK
  - bundled built-ins
  - Rust built-ins
  - stage
  - stages
paths:
  - "packages/extractors/**"
  - ".built-ins/extractors/**"
  - docs/design/proposals/embedded-transform-language.md
  - docs/design/proposals/extractor-sdks.md
links:
  - ".decisions/0017-correctness-over-zero-setup.md"
  - ".decisions/0019-extractors-are-stage-pipelines.md"
  - ".decisions/0037-compose-parts-of-any-extractors.md"
  - ".decisions/0038-starlark-for-bundled-built-ins.md"
  - ".decisions/0039-cel-and-starlark-boundary.md"
  - ".decisions/0068-extractors-take-data-conventions-not-hooks.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - docs/design/proposals/embedded-transform-language.md
---

# A built-in is customized in its ecosystem's language, or with Starlark when its format has none

## Decision

A team customizes a built-in extractor in the language that goes with what it
reads. A built-in for an ecosystem built on a programming language is customized
in that language: a stage of the team's own, on the extractor's native SDK
([0068](0068-extractors-take-data-conventions-not-hooks.md),
[0092](0092-built-ins-may-require-ecosystem-runtimes.md)). A built-in for a
format with no programming language of its own, such as an OpenAPI document, a
Kubernetes manifest or SQL DDL, is customized with a Starlark script that
composes its public stages, evaluated in the CLI
([0038](0038-starlark-for-bundled-built-ins.md)).

0038 and 0068 don't conflict, and neither replaces the other: 0068 and 0092 are
the rule for ecosystems that have a language, and 0038 is the rule for formats
that don't.

## Why

- **It's the owner's distinction.** In his words: "for ecosystems based around a
  proper programming language, the extractors would be based in that programming
  language, but the whole point of something like an open API spec is that
  there's no programming language and that's where we were looking at using
  Starlark".
- **Customization is in a language the team already has**
  ([0017](0017-correctness-over-zero-setup.md)). A Django or Go team writes
  Python or Go. A team maintaining an OpenAPI document has no language that goes
  with it: the services it describes may be written in several, and Rust, the
  language the built-in is written in, is one most teams don't write.
- **Starlark asks for nothing else.** A script needs no toolchain, build or
  process of its own, runs the same in every repository whatever its languages,
  and keeps the pipeline model every SDK shares
  ([0019](0019-extractors-are-stage-pipelines.md)).

## Implications

- Built-ins for code ecosystems don't offer Starlark scripts, and built-ins for
  formats with no language don't ask a team for an ecosystem SDK to customize
  them.
- For a format with no language, the Starlark script is the "stage in the team's
  own extractor" that 0068 means when data can't say a convention.
- A built-in for a format with no language stays in Rust, bundled with the CLI
  ([0092](0092-built-ins-may-require-ecosystem-runtimes.md)). Which of them
  offer scripts, and the experiment's terms, are
  [0038](0038-starlark-for-bundled-built-ins.md)'s.
- A team may still write a whole extractor of its own for such a format in any
  SDK language, composing the built-in's published parts
  ([0037](0037-compose-parts-of-any-extractors.md)). Starlark is how it
  customizes the built-in, not the only way to read the format.
- CEL stays a single predicate or value
  ([0039](0039-cel-and-starlark-boundary.md)).

## Rejected alternatives

- Native SDKs for every built-in, formats included: a team customizing its
  OpenAPI document would have to pick a language and install its toolchain, or
  write Rust, for a format that has neither.
- Starlark for every built-in, code ecosystems included: a second programming
  model beside the language the team already writes, which is why 0068 removed
  CEL hooks.
- A local extractor in Rust for a format with no language: a toolchain and a
  build for a few lines of house convention
  ([0038](0038-starlark-for-bundled-built-ins.md)).
