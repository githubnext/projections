---
id: '0103'
title: "A built-in name that moves to a package is deprecated for one minor release, then removed"
status: accepted
date: 2026-12-28
kind: decision
supersedes: []
superseded_by: []
keywords:
  - deprecated name
  - deprecated built-in
  - deprecation
  - deprecation warning
  - moved built-in
  - moves to a package
  - registry
  - NuGet
  - PyPI
  - Maven Central
  - bridge
  - interim
  - flip
  - removal
  - removal ledger
  - ledger
  - deprecated.json
  - since
  - next minor
  - one minor release
  - tools version
  - pending removals
paths:
  - packages/extractors/catalog/deprecated.json
  - packages/extractors/catalog/src/lib.rs
  - packages/cli/src/extractors.rs
  - packages/cli/src/explore/not_proposed.rs
  - tools/cli/src/lib/pending-removals.ts
  - tools/cli/src/commands/version.ts
links:
  - .decisions/0048-deprecation-optional-before-1-0.md
  - .decisions/0018-integrations-as-extractors.md
  - .decisions/0093-schema-field-replaced-in-three-steps.md
  - packages/extractors/catalog/deprecated.json
  - "https://github.com/githubnext/projections/issues/1787"
---

# A built-in name that moves to a package is deprecated for one minor release, then removed

## Decision

When a built-in extractor the CLI bundles moves out to a package a team
references from its ecosystem's registry
([0018](0018-integrations-as-extractors.md)), its built-in name keeps working,
deprecated, for one minor release, and is removed in the next. The removal
ledger, `packages/extractors/catalog/deprecated.json`, lists each such name with
its warning, and enforces the removal: `npm run tools -- version` records the
release that ships the deprecation, and refuses the next minor release while the
name's entry remains.

## Why

A definition that names a built-in is in every team's repository. Removing the
name in the release that moves the extractor fails every one of those
definitions at once, on the upgrade, before anyone has read why. One minor
release with a warning that names the package and how to reference it lets a
team move when it upgrades. Ending it after one release keeps the CLI from
carrying a second way to run each moved extractor, and the bridge that runs it,
for long.

The ledger makes the window hold. A deprecation nobody tracks outlives its "one
release" ([0048](0048-deprecation-optional-before-1-0.md)), so the release that
would ship past it can't.

## Implications

- The ledger is the warning's only source: the CLI prints an entry's `warning`
  when a definition runs the name, and `projections explore` lists a project it
  finds for the name as not proposed, with the same words. A warning names the
  package and how to reference it.
- An entry has no `since` until `tools version` sets it to the release that
  ships the deprecation. A patch of that release may still carry the name; the
  next minor release, and its prereleases, may not.
- Removing the name removes what runs only for it (its bridge, its embedded
  program) and its entry, in one change. Each entry cites the open issue that
  tracks the removal, as [0048](0048-deprecation-optional-before-1-0.md)
  requires.
- This is a separate ledger from `removed-in-v1.json`, with the same enforcement
  (`tools/cli/src/lib/pending-removals.ts`): that one holds schema fields due at
  a major release, checked against the schemas
  ([0093](0093-schema-field-replaced-in-three-steps.md)), and a name due at a
  minor release fits none of that.
- Other deprecations stay a choice made change by change
  ([0048](0048-deprecation-optional-before-1-0.md)); this fixes the window only
  for built-in names that move to a package.

## Rejected alternatives

- Removing the name in the release that moves the extractor: every definition
  that names it fails on upgrade, with nothing to warn first.
- Keeping the name until 1.0: the CLI carries the bridge, a second way to run
  each extractor, for as long as 0.x lasts.
- Mapping the old name to the package: the CLI would have to find and run a
  package the team's project references, which is the team's program's job, not
  the CLI's.
- Listing names in `removed-in-v1.json`: its entries are schema pointers checked
  against the v0 schemas and due at 1.0, and bending it to hold names due at a
  minor release weakens both checks.
