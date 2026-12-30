---
id: '0115'
title: A definition's words in other languages are files beside it
status: accepted
date: 2026-12-29
kind: decision
supersedes: []
superseded_by: []
keywords:
  - i18n
  - localization
  - translation
  - definition catalog
  - definition catalogs
  - messages/<locale>.json
  - messages folder
  - definitionCatalogs
  - JSON Pointer
  - noun forms
  - definitionDigest
paths:
  - packages/cli/src/runtime/catalogs.rs
  - packages/cli/src/artifact/catalog.rs
  - packages/cli/src/layout.rs
  - packages/schemas/src/typebox/definition-catalog.ts
  - docs/contracts/definitions.md
links:
  - .decisions/0099-catalogs-are-typed-data.md
  - .decisions/0074-presentation-data.md
  - docs/design/proposals/internationalization.md
  - "https://github.com/githubnext/projections/issues/1903"
---

# A definition's words in other languages are files beside it

## Decision

- A definition's catalogs are files in its folder: one per language,
  `messages/<locale>.json`, named by its BCP 47 tag. `projection.json` doesn't
  change and keeps the definition's text in its source language.
- A catalog's keys are JSON Pointers to the definition's text (`/title`, a
  kind's `noun`, a field's `phrase`), or message IDs it rewords for that
  projection's views. A noun carries its forms, keyed by its language's plural
  categories, and the grammar its messages select on.
- The CLI reads the catalogs with the definition and checks them against it: a
  pointer to text the definition doesn't have, or a catalog that doesn't fit its
  schema, makes the definition invalid. Hosts get the catalogs as data, recorded
  with each extraction, never by reading the files themselves.
- Catalogs stay outside `provenance.definitionDigest`, even when an extractor's
  declared sources include the definition's folder: changing a translation never
  keeps two extractions from being compared.

This settles where a definition keeps its catalogs, which 0099 left to step 3 of
the proposal; everything in 0099 stands.

## Why

- Translators and their tools work on one file per language, and a translation
  never edits the definition.
- The definition is data, so its catalogs are checked against it, as a
  renderer's typed catalog is checked by its compiler.
- Words, like `presentation` ([0074](0074-presentation-data.md)), change how a
  projection reads, not what it compares.

## Implications

- A definition's catalogs follow it wherever its extractions go: a saved
  extraction, a CI artifact and a shared page word the projection the same way.
- Only a definition in its own folder has catalogs; a flat-layout definition has
  none.
- A catalog's shape is a published schema, `definition-catalog/v0.json`, so
  editors check it as it is written.

## Rejected alternatives

- Hosts reading the catalog files when a projection is viewed: a saved
  extraction or a shared artifact would lose its words, and hosts would read the
  repository themselves.
- One catalog file for all languages: every translation would edit the same
  file.
