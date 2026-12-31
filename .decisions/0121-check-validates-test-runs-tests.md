---
id: '0121'
title: '`check` validates, and `test` runs tests and code'
status: accepted
date: 2026-12-30
kind: decision
supersedes: []
superseded_by: []
keywords:
  - projections check
  - projections test
  - check
  - test
  - tests
  - testing
  - validate
  - validation
  - static
  - static check
  - check --static
  - check --all
  - type check
  - comparator tests
  - comparator.test.yaml
  - rule tests
  - rules.test.yaml
  - extractor tests
  - extractor.test.yaml
  - renderer tests
  - renderer checks
  - test renderers
  - test extractors
  - test comparators
  - test rules
  - audits
  - determinism
  - trust
  - --trust
  - command names
  - verbs
  - naming
  - cargo check
  - cargo test
  - verification
paths:
  - packages/cli/src/check/**
  - packages/cli/src/comparator_tests/**
links:
  - docs/design/proposals/cli-verification.md
  - https://github.com/githubnext/projections/pull/2084
---

# `check` validates, and `test` runs tests and code

## Decision

`projections check` validates and runs nothing. It reads definitions, rules
files, comparator files, renderer manifests and bundles, and a supplied
extraction, and judges them. It never runs a test case, an extractor, a build or
a browser, and it never takes `--trust`. `projections test` runs every test file
(`comparator.test.yaml`, `rules.test.yaml`, `extractor.test.yaml`) and
everything that runs code: extractors and their audits, renderer builds, and
renderer tests in a browser. It runs them by kind: `comparators`, `rules`,
`extractors`, `renderers`. Whatever a file calls a test, `projections test`
runs.

## Why

- A verb should say what it costs and whether it runs code. "Check" reads like a
  type check: fast, and safe to run on every save, in a pre-commit hook or on a
  fork's pull request.
- A file named `*.test.yaml` is run by a command named `test`, even when its
  cases run nothing but a sandboxed interpreter. Cargo splits the same way:
  `cargo check` and `cargo test`. So does this repository's own `tools check`
  and `tools test`.

## Implications

- New verification that runs nothing joins `check`; anything with test cases, or
  anything that runs an extractor, a build or a browser, joins `test`.
- Without `--trust`, `test` runs what needs no trust and lists what it skipped
  and why.
- In CI, `test` examines only the checked-out commit (0003).
- The Action runs neither command. `enforce`, `validate` and `doctor` stay verbs
  of their own.
- A team's pipeline is `projections check`, then `projections test --trust`.

## Rejected alternatives

- One `check` tiered by flags: it still calls running a program a check, and its
  files say "test".
- A command per part (`projections extractor test`): several commands where a
  team wants two.
