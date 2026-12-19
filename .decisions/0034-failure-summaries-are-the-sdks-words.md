---
id: '0034'
title: "A failure summary behind a failed tool is the SDK's own words, and says where the whole error is"
status: accepted
date: 2026-12-19
kind: decision
supersedes: []
superseded_by: []
keywords:
  - failure report
  - failure summary
  - summary
  - redaction
  - secrets
  - credentials
  - tool output
  - stderr
  - run's log
  - actionable
  - fail
  - extractor SDK
paths:
  - "packages/extractors/sdk/**"
  - "packages/extractors/sdk-go/**"
  - "packages/extractors/sdk-dotnet/**"
  - "packages/sdk/src/extractor/**"
  - "packages/cli/python/**"
  - "packages/cli/src/runtime/**"
links:
  - "docs/contracts/extractors.md#failures-and-warnings"
  - ".decisions/0033-no-shell-string-parsing.md"
---

# A failure summary behind a failed tool is the SDK's own words, and says where the whole error is

## Decision

When an extractor fails with an error it didn't report itself, and a failed tool
is behind that error, the SDK's failure summary is only the SDK's own words: the
program (named only by the SDK's own tool runner, else `A command`), how it
ended, and which of the SDK's pipeline stages failed. Every summary that leaves
the tool's output out is followed by where the whole error is: in a pull request
comment, a job summary or annotations, the run's log, linked; locally, the file
the CLI wrote it to. An extractor that wants its own words in the summary
reports its failure with `fail`.

## Why

What a tool was given or wrote, and any message built from it, can hold a
credential, and a summary is shared beyond the run's log. Filtering other
messages for the tool's text was bypassed again and again: a quote of part of a
line, the text in another encoding. A summary that says only
`A command exited with exit code 1` would leave people stuck, though, unless it
says where to look next.

## Implications

- Every SDK writes the whole error to stderr, the run's log, and the shared
  `failures` conformance cases hold every SDK to the rule.
- The runner's shared envelope already ends with
  `What the tool said is in the run's log (…).` when the extractor wrote to
  stderr. Locally, the CLI keeps the whole stderr reachable and names where.
- Every SDK has a tool runner that takes an argument list, never a shell
  command, under the same trust and environment rules and with bounded output,
  and an optional `purpose`: what the extractor was doing, in its author's
  words. The summary leads with it
  (`Reading the project's packages failed: npm exited with exit status: 1`). It
  is the author's text, not a tool's, so the author keeps tool output and
  secrets out of it. Rust (`Context::run`, `execute`, `run`) and .NET
  (`ToolCommand.Purpose`) take one first; TypeScript, Python and Go gain runners
  that do.

## Rejected alternatives

- Keeping every message that doesn't repeat the tool's output: a partial quote
  or another encoding of it gets through.
- Keeping a wrapper's words up to its first colon: the words themselves can hold
  the token (`Token s3cr3t rejected`).
- A summary without a pointer to the whole error: it isn't actionable.
