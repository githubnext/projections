---
id: '0073'
title: Reads of the analyzed checkout open each component relative to the directory before it
status: accepted
date: 2026-12-26
kind: decision
supersedes: []
superseded_by: []
keywords:
  - symlink
  - junction
  - reparse point
  - no-follow
  - O_NOFOLLOW
  - openat
  - NtCreateFile
  - check-then-open
  - TOCTOU
  - open_beneath
  - read_beneath
  - read_link_beneath
  - working tree
  - extractor input
paths:
  - 'packages/extractors/sdk/src/beneath.rs'
  - 'packages/extractors/sdk/src/beneath/**'
  - 'packages/extractors/sdk/src/paths.rs'
  - 'packages/extractors/sdk/src/source.rs'
  - 'packages/cli/src/runtime/entries.rs'
  - 'packages/cli/src/runtime/capture/**'
  - 'packages/cli/src/explore/files.rs'
links:
  - 'https://github.com/githubnext/projections/pull/1802'
  - packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Paths/NoFollow.cs
---

# Reads of the analyzed checkout open each component relative to the directory before it

## Decision

When the runner or the Rust extractor SDK reads a file of the checkout it
analyzes, it opens `root` as given and then each component below it relative to
the handle of the directory before it, holding that directory open while it
opens the next. A symlink or junction at any component below `root` is refused
at the open itself, not only by an earlier check. The Rust SDK's `open_beneath`,
`read_beneath` and `read_link_beneath` do it, and the runner uses them, so there
is one implementation:

- Unix: `openat` with `O_DIRECTORY | O_NOFOLLOW` for each directory (opened only
  to search it, `O_PATH` or `O_SEARCH`, when it may be searched but not read, as
  a lookup by path allows), and `O_NOFOLLOW | O_NONBLOCK` for the file, which
  must then be a regular file.
- Windows: `NtCreateFile` relative to the parent's handle, with
  `FILE_OPEN_REPARSE_POINT` and `OBJ_DONT_REPARSE`, each directory held to
  traverse (not list) without delete sharing; a reparse point is refused.

A path may still be checked first, by path, for its familiar errors (a missing
file, a path outside the scope, a link the reader refuses). The check never
stands in for the open: only a handle-relative open reads.

## Why

Checking each parent with `lstat` and then opening the whole path again from the
root leaves a window: a directory swapped for a link between the check and the
open redirects the read out of the checkout. The .NET SDK already opens
handle-relative on every operating system, and the Java SDK does the same
([#1802](https://github.com/githubnext/projections/pull/1802)); this brings the
Rust SDK and the runner in line, with the same errors.

## Implications

- A new reader of the analyzed checkout uses `open_beneath` (or `read_beneath`),
  never `root.join(relative)` and a no-follow open of the last component.
- Paths handed to an external tool, which opens them itself, are outside this
  decision: the tool follows what it follows.
- Reading a link's target below a root is supported only on Unix; the runner
  skips symlinks on Windows.
