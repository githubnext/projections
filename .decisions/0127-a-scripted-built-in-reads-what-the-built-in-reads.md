---
id: '0127'
title: A scripted built-in reads what the built-in reads
status: accepted
date: 2026-12-31
kind: decision
supersedes: []
superseded_by: []
keywords:
  - Starlark
  - script
  - scripts
  - scripted built-in
  - scripted extractor
  - extractor.script
  - extractor.builtin
  - scope
  - execution.scope
  - inferred scope
  - effective scope
  - out of scope
  - IDs
  - rename
  - nuget-dependencies
  - assetsPaths
paths:
  - packages/cli/src/runtime/extract.rs
  - "packages/extractors/starlark/**"
  - docs/guides/starlark-scripts.md
links:
  - .decisions/0053-a-definition-names-its-script-and-built-in.md
  - .decisions/0120-every-built-in-can-be-customized.md
  - docs/guides/starlark-scripts.md
---

# A scripted built-in reads what the built-in reads

## Decision

A built-in composed by a Starlark script reads what the same built-in reads
without one: the scope its inputs imply (the files they name, or the whole
revision for a NuGet restore of a project outside the projection), else, in a
nested project, the project. A definition's `execution.scope` replaces it, as it
does for the built-in alone. A script that reads beyond that scope fails as out
of scope, saying to declare what it reads in the definition's scope. So adding a
script that changes nothing can't change what the extraction reads, or rename or
drop an item.

## Why

A NuGet import without a script reads only its assets files, so it identifies
each project by its assets file's path. With a script that only returned
`nuget.defaults(options)`, the same definition read the whole projection, found
the `.csproj` the repository tracks, and identified the project by that file
instead, so its projects and packages read as removed and added. A script is how
a team customizes a built-in ([0120](0120-every-built-in-can-be-customized.md)),
and adding one shouldn't change what the built-in does on its own.
[0053](0053-a-definition-names-its-script-and-built-in.md) already says a
scripted built-in runs with the built-in's scope; this record says what that
scope is.

## Implications

- Every built-in that offers scripts takes its own inferred scope when a script
  composes it, now and as more offer them.
- A script whose stages read files the built-in's inputs don't name lists them
  in the definition's `execution.scope`, which replaces the inferred scope.
- A scripted definition still takes none of the built-in's default relevance
  hints: the script is a file of its own, and may read others.

## Rejected alternatives

- Identifying a NuGet import's projects by their assets files whatever is in
  scope: it fixes only NuGet, and any other built-in whose result depends on
  what it can see would rename items the same way.
- Documenting that adding a script can rename items once: it leaves the trap in
  every built-in, for a change meant to customize, not move, what it draws.
