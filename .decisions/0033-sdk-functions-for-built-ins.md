---
id: '0033'
title: A built-in's missing SDK function is added publicly, without sign-off
status: accepted
date: 2026-12-19
kind: decision
supersedes: []
superseded_by: []
keywords:
  - SDK
  - public API
  - new API
  - SDK function
  - built-in
  - built-ins
  - internal helper
  - InternalsVisibleTo
  - sign-off
  - approval
  - changelog
paths:
  - "packages/extractors/sdk/**"
  - "packages/extractors/sdk-go/**"
  - "packages/extractors/sdk-dotnet/**"
  - "packages/sdk/**"
  - "packages/cli/python/**"
links:
  - ".decisions/0009-public-sdks-for-first-party.md"
---

# A built-in's missing SDK function is added publicly, without sign-off

## Decision

When a built-in needs a function an SDK lacks, whoever writes the built-in adds
it to that SDK's public API without asking, provided it is documented, tested,
safe by construction, named consistently with the other SDKs, and in the
changelog. A new SDK concept still needs the owner's sign-off. Removing a
function follows the pre-1.0 changelog rule.

## Why

[0009](0009-public-sdks-for-first-party.md) already commits the SDKs to growing
with the built-ins, and the SDKs are pre-1.0, so a function can still change.
Waiting for sign-off on each one only delays the built-in.

## Implications

- A built-in never gets private access to an SDK in place of a function: no
  `InternalsVisibleTo`, internal export or copied helper.

## Rejected alternatives

- Internal helpers with recorded exceptions to 0009: they weaken 0009, and
  extractor authors end up copying them.
