---
id: '0232'
title: 'Every SDK reads back what it writes'
status: accepted
date: 2027-01-01
supersedes: []
superseded_by: []
keywords:
  - extraction format
  - format feature
  - writer
  - reader
  - public reader
  - read back
  - round trip
  - readWritten
  - read_written
  - ReadWritten
  - replay
  - replayed extraction
  - saved extraction
  - exact numbers
  - exactNumber
  - reserved forms
  - escape
  - tilde
  - extractor SDK
  - SDK
  - conformance
paths:
  - 'packages/extractors/sdk/**'
  - 'packages/extractors/sdk-*/**'
  - 'packages/sdk/src/extractor/**'
  - 'packages/cli/python/projections/**'
  - 'packages/schemas/fixtures/sdk/**'
links:
  - docs/contracts/extractions.md
---

# Every SDK reads back what it writes

## Decision

An extraction format feature ships a writer and a public reader in every SDK.

## Why

Extractors replay extractions that other writers wrote: a saved one, or a
built-in's program in another language. Without a public reader, each one
decodes the format by hand or writes it back wrong, and a writer tested in only
one direction promises no round trip.

## Implications

- Each SDK's reader follows its language's idioms
  ([0208](0208-integrations-in-their-ecosystems-language.md)), and the shared
  conformance cases check both directions: what every SDK writes, and that it
  reads the same written extraction back to the same values.
