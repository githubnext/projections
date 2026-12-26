---
id: '0034'
title: "A failure summary is the SDK's own words, and says where the whole error is"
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

# A failure summary is the SDK's own words, and says where the whole error is

## Decision

What reaches a shared summary is explicitly authored for it: the SDK's own
words, a `fail()` reason, a `purpose`, or messages an extractor opted in to
share. Nothing else does.

So when an extractor fails with an error it didn't report itself, the SDK's
failure summary is only words the SDK chose: for a failed tool, the program
(named only by the SDK's own tool runner, else `A command`) and how it ended;
which of the SDK's pipeline stages failed; otherwise that the extractor failed,
with the error's type where the language has one. Never an error's message. An
extractor that wants its own words in the summary reports its failure with
`fail`. Or it opts in, through a public option in every SDK (Rust's
`Summaries::Messages`, Go's `SummariesMessages`, .NET's `Summaries.Messages`,
TypeScript's `setSummaries('messages')`, Python's `set_summaries("messages")`),
which designates its errors' messages for output: its author keeps tool output
and secrets out of them, and a failed tool still says only the SDK's words.
Every summary is followed by where the whole error is: in a pull request
comment, a job summary or annotations, the run's log, linked; locally, the file
the CLI wrote it to.

## Why

What a tool was given or wrote, and any message built from it, can hold a
credential, and a summary is shared beyond the run's log. Filtering messages for
the tool's text was bypassed again and again: a quote of part of a line, the
text in another encoding, an error type that keeps a tool's output (decoded
bytes, a remote traceback, an argument a library refused). Each language has
more such types than any list can hold; a summary built only from the SDK's own
words keeps them out by construction. It is still actionable: it says where the
whole error is, and `fail` shares a reason.

## Implications

- Every SDK writes the whole error to stderr, the run's log, and the shared
  `failures` conformance cases hold every SDK to the rule: a raised error's
  summary starts with the shared words and repeats none of its messages, and
  every failure comes with stderr for the summary to point to.
- The runner's shared envelope always ends with where the whole error is: in CI,
  `The whole error is in the run's log (…).`, linked when CI says where the log
  is; locally, `The whole error is in ~/Library/Caches/projections/logs/….log`,
  a file the CLI writes holding the extractor's whole stderr, credentials
  removed. A built-in that cuts a tool's output says where the rest is
  (`[N more lines of output omitted; the whole error is in the run's log]`) and
  writes all the tool said to stderr.
- Each SDK's guide shows `fail` as the way to share why an extractor failed.
- The built-ins (Rust, the Go helpers and the C# .NET built-ins) don't opt in:
  each reports its user-facing failures with `fail`, a summary in its own words
  of what went wrong and what to do (which input to set, which step to run
  first), with the tool's, library's or file's text as the first error's
  message, located where it knows where. Any other error of theirs is said in
  the SDK's words, as a custom extractor's is.
- A `purpose` is authored text too: every SDK's tool runner takes an optional
  one, what the extractor was doing, in its author's words, and the summary
  leads with it in either mode, once
  (`Building the application failed: npm exited with exit code 1`). Its author
  keeps tool output and secrets out of it.
- Every SDK has that tool runner (TypeScript's and Python's `Request.run`,
  Rust's `Context::tool`, Go's `Request.Run`, .NET's `Request.Run`): an argument
  list, never a shell, with the same environment, trust and output bounds, whose
  failure the summary names in the SDK's words.

## Rejected alternatives

- Keeping every message unless its error is a known shape that can hold a tool's
  output or argument: each language has more such shapes than a list can hold,
  and every review found another.
- Keeping every message that doesn't repeat the tool's output: a partial quote
  or another encoding of it gets through.
- Keeping a wrapper's words up to its first colon: the words themselves can hold
  the token (`Token s3cr3t rejected`).
- A summary without a pointer to the whole error: it isn't actionable.
