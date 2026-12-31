---
id: '0119'
title: A producer's words are a catalog beside it, chosen from closed sets, never assembled from fragments
status: accepted
date: 2026-12-30
kind: decision
supersedes: []
superseded_by: []
keywords:
  - i18n
  - localization
  - translation
  - structured message
  - structured messages
  - producer catalog
  - messages/en.json
  - message ID
  - words
  - terms
  - fragments
  - failure summary
  - violation message
paths:
  - packages/comparators/rules/messages/**
  - packages/extractors/sdk/messages/**
  - packages/comparators/rules/src/structural/evaluate/words/**
  - packages/engine/src/messages/**
  - packages/schemas/src/typebox/words.ts
  - docs/design/proposals/internationalization.md
links:
  - .decisions/0099-catalogs-are-typed-data.md
  - .decisions/0115-definition-catalogs-are-files-beside-it.md
  - .decisions/0034-failure-summaries-are-the-sdks-words.md
  - docs/design/proposals/internationalization.md
  - "https://github.com/githubnext/projections/issues/1903"
---

# A producer's words are a catalog beside it, chosen from closed sets, never assembled from fragments

## Decision

- Each producer of text a viewer reads (the Engine, each comparator, the CLI and
  the extractor SDKs) keeps its English messages in one MessageFormat 2 catalog
  file beside its code, `messages/en.json`, in the shape of a definition's
  catalogs (0115). Rust embeds it and formats its English fallback from it, and
  the schemas package generates the TypeScript type of its IDs and arguments, so
  hosts read it typed.
- A message's ID is its producer, a dot, and a kebab-case name for what it says
  (`engine.duplicate-id`, `rules.value-outside`, `sdk.tool-exited`). An ID
  changes only when the message's meaning does, never with its English.
- No sentence is assembled from worded fragments. Where words vary over a closed
  set (a built-in relationship kind's verb, how a tool ended), one message
  selects among variants by an argument. Words a definition declares (its
  relationship kinds, its nouns) are terms: entries with their grammatical
  forms, which a message selects from as it does a definition's nouns.
- Texts that belong together stay separate messages shown together, in order (an
  extractor's purpose, then how it failed), never one inside another.

This settles how producers' catalogs meet 0099, which left it to step 4;
everything in 0099 stands.

## Why

- One file per producer is the single source of the English: Rust's fallback and
  the hosts' types both come from it, so they can't drift, and a translator
  works on the same shape as a definition's catalogs.
- A prefix by producer keeps IDs from colliding in one viewer's catalogs, and an
  ID tied to meaning rather than wording lets English be reworded without
  breaking a translation.
- A sentence built from fragments can't be translated: word order, agreement and
  case differ by language. A selector over a closed set keeps each sentence
  whole, and terms carry the forms a language needs to agree with them.

## Implications

- A producer's structured message is a list of `{id, args}` shown in order,
  beside its English, which stays required: usually one message, two where texts
  belong together.
- A team's own words (a rule's description or CEL message, an extractor's `fail`
  summary, an extractor's purpose) are arguments or stay English: they never get
  IDs of ours.
- A test checks that every ID a producer emits is in its catalog, and that the
  catalog formats to the English the producer writes.

## Rejected alternatives

- A TypeScript module per producer with a generated JSON copy for Rust: Rust
  would depend on a TypeScript build.
- A table of messages in Rust that generates JSON for hosts: the catalog would
  live in code rather than data, unlike every other catalog.
- IDs without a producer prefix: collisions would be caught only by a check.
- A message whose argument is another message's formatted text: it is a fragment
  by another name.
