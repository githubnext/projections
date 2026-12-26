---
id: '0029'
title: CEL is each extractor's own choice, not a central tier
status: superseded
date: 2026-12-18
kind: decision
supersedes: []
superseded_by:
  - '0068'
keywords:
  - CEL
  - Common Expression Language
  - expressions
  - expression language
  - hooks
  - CEL hooks
  - options
  - conventions
  - tiers
  - central tier
  - tier 2
  - rules
  - structural rules
  - comparators
  - custom comparators
  - utilities
  - Rust SDK hooks feature
  - prisma-schema
  - go-orm-schema
  - declarative
  - configuration
paths:
  - "packages/extractors/**"
  - "packages/sdk/**"
  - docs/design/proposals/extractor-sdks.md
links:
  - "https://github.com/githubnext/projections/pull/1309"
  - docs/design/proposals/extractor-sdks.md
---

# CEL is each extractor's own choice, not a central tier

## Decision

Whether an extractor's options accept an expression language is that extractor's
own design, with no central enforcement. We encourage CEL when an extractor
wants expressions, and the SDKs may offer optional CEL utilities. CEL in
structural rules and custom comparators is unchanged.

## Why

Extractors differ in what their users need to express, and a central tier would
force one shape on all of them. Encouraging CEL, with shared utilities, still
keeps the expressions teams write consistent.

## Implications

- Conventions come as an extractor's options, whose schema it declares and core
  validates, then as a team's own extractor that composes a published one's
  stages.
- `prisma-schema` and `go-orm-schema` keep their CEL hooks as their own options,
  with no change in behavior. The Rust SDK's `hooks` feature is one of the
  optional utilities.
- Structural rules and comparator files still use CEL, as before.
- An option's expression holds a single predicate or value; anything that needs
  a stage is code ([0039](0039-cel-and-starlark-boundary.md)).

## Rejected alternatives

- A central CEL tier between options and code that every extractor implements:
  it would force one shape of expression on extractors whose users need
  different ones, and make every extractor implement it.
