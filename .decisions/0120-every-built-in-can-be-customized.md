---
id: '0120'
title: Conventions are code, and every built-in can be customized
status: accepted
date: 2026-12-30
kind: decision
supersedes: ['0117']
superseded_by: []
keywords:
  - conventions are code
  - customize a built-in
  - customizing built-ins
  - customization
  - customisation
  - customize
  - house conventions
  - team conventions
  - conventions
  - data conventions
  - inputs.conventions
  - conventions/v0.json
  - deprecated
  - deprecation
  - documentation tags
  - doc tags
  - tags
  - "@pii"
  - "@owner"
  - ready-made stage
  - ready-made stages
  - stage library
  - extractor options
  - options
  - settings
  - framework configuration
  - naming strategy
  - NamingStrategy
  - TablePrefix
  - table prefix
  - hooks
  - CEL hooks
  - option hooks
  - expression
  - expression language
  - CEL
  - Common Expression Language
  - prisma-schema
  - go-orm-schema
  - "@githubnext/projections-prisma"
  - stage
  - stages
  - stage factory
  - programming model
  - code ecosystem
  - ecosystem language
  - native SDK
  - language SDK
  - extractor SDK
  - parity
  - Starlark
  - starlark-rust
  - script
  - scripts
  - scripting
  - embedded transform language
  - language-less
  - everything else
  - every built-in
  - customization story
  - reads the repository
  - code statistics
  - code-statistics
  - repository-map
  - command-output
  - scip-file-references
  - lockfiles
  - dependency lockfiles
  - language-neutral formats
  - no programming language
  - OpenAPI
  - openapi-spec
  - Kubernetes
  - kubernetes-resources
  - SQL DDL
  - bundled built-ins
  - Rust built-ins
  - experimental
  - trust
  - --trust
paths:
  - "packages/extractors/**"
  - ".built-ins/extractors/**"
  - "packages/cli/**"
  - packages/schemas/src/typebox/conventions.ts
  - docs/contracts/conventions.md
  - docs/design/proposals/embedded-transform-language.md
  - docs/design/proposals/extractor-sdks.md
links:
  - ".decisions/0012-additive-schemas.md"
  - ".decisions/0017-correctness-over-zero-setup.md"
  - ".decisions/0019-extractors-are-stage-pipelines.md"
  - ".decisions/0021-built-ins-from-public-parts.md"
  - ".decisions/0037-compose-parts-of-any-extractors.md"
  - ".decisions/0039-cel-and-starlark-boundary.md"
  - ".decisions/0048-deprecation-optional-before-1-0.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - ".decisions/0100-how-a-built-in-is-customized.md"
  - ".decisions/0102-built-ins-bundled-until-their-package-publishes.md"
  - ".decisions/0116-prisma-read-by-the-prisma-package.md"
  - ".decisions/0117-conventions-are-code.md"
  - docs/contracts/conventions.md
  - docs/design/proposals/embedded-transform-language.md
  - docs/design/proposals/extractor-sdks.md
  - "https://github.com/githubnext/projections/pull/1256"
  - "https://github.com/githubnext/projections/pull/1343"
  - "https://github.com/githubnext/projections/issues/2057"
---

# Conventions are code, and every built-in can be customized

## Decision

A team customizes a built-in extractor with options first, and with code for
anything else:

- **Options.** An extractor's settings are data: its inputs, including how the
  framework it reads is configured, such as a naming strategy's table prefix.
  They take no expression language and no hooks. A team's own conventions, such
  as documentation tags that mark personal data or an owner, are not options.
- **A stage in the ecosystem's language.** A built-in for an ecosystem built on
  a programming language is customized with a stage of the team's own, written
  in that language on the built-in's native SDK
  ([0092](0092-built-ins-may-require-ecosystem-runtimes.md)). Its library
  exports ready-made stages for common conventions, such as drawing a
  documentation tag as data, so the simplest customization is one line of code,
  and a team that needs more writes its own stage beside them.
- **A Starlark script for everything else.** A built-in with no programming
  language of its own to be customized in, whether it reads a format such as an
  OpenAPI document, a Kubernetes manifest or SQL DDL, or reads the repository
  itself, such as its code statistics, is customized with a Starlark script that
  composes its public stages, evaluated in the CLI. Every built-in has one of
  these ways to be customized; none is left with options alone. Scripts are
  experimental and run only with `--trust`.
- **CEL holds a single predicate or value**, in structural rules and custom
  comparators ([0039](0039-cel-and-starlark-boundary.md)). Anything that needs a
  stage is code.
- **A team can always write its own extractor**, in any SDK language, composing
  the published extractors' parts available in that language
  ([0037](0037-compose-parts-of-any-extractors.md)).

## Why

This restates [0117](0117-conventions-are-code.md) with one change: Starlark
scripts cover every built-in with no programming language of its own to be
customized in, not only those that read a format, so that every built-in can be
customized.

- **Every built-in has a customization story.** The owner's rule: "by default
  all extractors need to have a good customization story and so anything that
  doesn't have some other customization story by default we'd then be looking at
  Starlark." A built-in that reads the repository itself (its code statistics,
  its file references, a command's output) or a lockfile has no ecosystem SDK to
  be customized in, just as a format doesn't, and without a script a team's only
  way past its options would be writing a whole extractor.
- **One form for what a team means.** Most teams end up writing code for some
  convention. A data form beside code makes them ask whether the two work
  together, and whether outgrowing the data means rewriting it as code. A
  ready-made stage is already code: outgrowing it is writing a stage beside it,
  with nothing to translate.
- **Data no longer saves trust.** Once a built-in moves out as a package that a
  team runs from a program of its own
  ([0102](0102-built-ins-bundled-until-their-package-publishes.md)), that
  program needs the ecosystem's runtime and `--trust` whether or not it adds a
  stage. Data would save a team a line of code, not trust or a toolchain.
- **No vocabulary to rebuild in every SDK.** Only `prisma-schema` and
  `go-orm-schema` read conventions, and both move to their native SDKs. Keeping
  `inputs.conventions` would mean rebuilding its sections, checks and schema in
  each SDK and keeping them in parity. And a Prisma 8 contract carries no
  documentation comments, so a tag convention finds nothing there
  ([0116](0116-prisma-read-by-the-prisma-package.md)).
- **A framework's configuration is an input.** GORM's
  `NamingStrategy{TablePrefix}` says how the framework names tables, not what
  the team means by them, and the reader needs it to give the names the database
  has.
- **One way beyond options.** Expression hooks were a second programming model
  beside stages, with another language to learn, check, bound and document. A
  stage keeps the pipeline model every SDK shares
  ([0019](0019-extractors-are-stage-pipelines.md)), with its language's errors,
  tests and versioning ([0021](0021-built-ins-from-public-parts.md)).
- **A language the team already has**
  ([0017](0017-correctness-over-zero-setup.md)). A Django or Go team writes
  Python or Go. A format, or a repository as a whole, has no language that goes
  with it: the services an OpenAPI document describes may be written in several,
  and Rust, which these built-ins are written in, is one most teams don't write.
  A Starlark script needs no toolchain, build or process of its own and runs the
  same in every repository.

## Implications

- `inputs.conventions` is deprecated, with a tracking issue for its removal
  ([#2057](https://github.com/githubnext/projections/issues/2057),
  [0048](0048-deprecation-optional-before-1-0.md)). `prisma-schema` and
  `go-orm-schema` keep reading it until they move out of the CLI as packages,
  and those packages don't take it: `@githubnext/projections-prisma` never has,
  and the Go SDK's `goorm`, which reads it for the bundled `go-orm-schema`,
  stops when that moves out. What describes the framework, such as GORM's table
  prefix, becomes an option of the package's own.
- A built-in's library exports ready-made stages for the conventions teams
  commonly have, composed like any stage, so a team's tag convention is one
  line: on Prisma 5–7 schemas, a `tags` stage after the tables,
  `schemaDefaults(options).after(PRISMA.TABLES, tags({pii: 'column', owner: 'table'}))`.
- `conventions/v0.json` stays additive within v0
  ([0012](0012-additive-schemas.md)): its sections stay, and its CEL hook
  properties stay, marked `deprecated`, though the CLI already rejects them. A
  v1 schema leaves them out, with the other legacy paths.
- A definition that gives a CEL hook fails to load, naming where it is and
  saying to write a stage instead. New extractors and SDKs don't add expression
  options or CEL utilities.
- Built-ins for code ecosystems don't offer Starlark scripts, including one
  still bundled until its ecosystem's package publishes: it's customized in that
  language once the package does. Built-ins with no language of their own stay
  in Rust, bundled with the CLI
  ([0092](0092-built-ins-may-require-ecosystem-runtimes.md)), and don't ask a
  team for an ecosystem SDK.
- Built-ins that read the repository itself or a tool's output, such as
  `code-statistics`, `repository-map`, `command-output` and
  `scip-file-references`, and the lockfile readers, offer scripts like the
  format built-ins do, each once its library exports a factory for each stage.
- A script composes the built-in's public stages within that one extractor, like
  any local extractor ([0021](0021-built-ins-from-public-parts.md)). It binds to
  stages a factory makes with their options captured
  ([0019](0019-extractors-are-stage-pipelines.md)), so a built-in offers scripts
  only once its library exports a factory for each stage.
- While scripts are experimental, their docs say so and the script surface may
  change in any release. Whether Starlark stays is decided after real use.
- A script runs only with `--trust`, like any local extractor: starlark-rust
  isn't hardened against malicious code. Running scripts in an OS-sandboxed
  worker is the condition for lifting that.

## Rejected alternatives

- Porting `inputs.conventions` into each SDK package: the same sections, checks
  and schema rebuilt and kept in parity in every language, and a second path
  beside code that a team translates when it outgrows it.
- Keeping [0100](0100-how-a-built-in-is-customized.md) as it is, conventions as
  data first: once built-ins are packages, data saves no trust, only a line of
  code, and it finds nothing in a Prisma 8 contract.
- Keeping [0117](0117-conventions-are-code.md) as it is, scripts only for
  formats: a built-in that reads the repository itself, or a lockfile, would be
  left with options alone, and a team's only way past them would be writing a
  whole extractor.
- Expression hooks in extractor options: a second programming model beside
  stages, where the team's own language or a script already does the job.
- Native SDKs for every built-in, formats included: a team customizing its
  OpenAPI document would have to pick a language and install its toolchain, or
  write Rust, for a format that has neither.
- Starlark for every built-in, code ecosystems included: a second programming
  model beside the language the team already writes.
- A local extractor in Rust for a built-in with no language: a toolchain and a
  build for a few lines of house convention.
- Removing the deprecated hook properties from `conventions/v0.json` now: it
  would narrow a v0 schema ([0012](0012-additive-schemas.md)).
