---
id: '0112'
title: A declared path stays in the repository and is never read through a link
status: accepted
date: 2026-12-28
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - declared path
  - declared paths
  - input path
  - inputs
  - anchor
  - anchors
  - subject
  - project path
  - repository path
  - dot dot
  - '..'
  - parent directory
  - lexical
  - normalize
  - normalization
  - absolute path
  - backslash
  - separator
  - symlink
  - junction
  - link
  - escape
  - traversal
  - path traversal
  - leave the repository
paths:
  - 'packages/extractors/sdk*/**'
  - 'packages/extractors/sdk/src/paths.rs'
  - 'packages/schemas/fixtures/sdk/**'
links:
  - 'https://github.com/githubnext/projections/issues/1787'
  - '.decisions/0072-runner-gives-a-link-free-copy.md'
  - '.decisions/0073-reads-open-relative-to-each-directory.md'
  - docs/contracts/extractors.md
---

# A declared path stays in the repository and is never read through a link

## Decision

Every extractor SDK and built-in resolves a path a definition declares in the
same way. The path is resolved from the project lexically, without asking the
file system, with `/` as its only separator and `.` and `..` as steps: a
declared path that contains `\` is an input error that says to use `/`. It may
leave the project but never the repository: an absolute path, or one whose `..`
steps climb above the repository's root, is an input error. It is never read
through a symlink or junction at any component, either by opening each component
relative to the directory before it
([0073](0073-reads-open-relative-to-each-directory.md)) or by reading the
runner's copy with no links in it
([0072](0072-runner-gives-a-link-free-copy.md)).

## Why

- **One answer in every language.** The same definition names the same files
  whichever SDK or built-in reads it, so moving a built-in to its ecosystem's
  language never changes what it reads.
- **Lexical, not the file system's.** Asking the file system resolves a link
  before the check sees it. A path resolved from its text alone means the same
  on every operating system and in every reading mode, Git objects included.
- **The project, not the repository, is the soft edge.** A monorepo's projects
  share files above them (`../shared`), which a definition may name. The
  repository is the hard edge: nothing outside it is part of the revision.
- **`/` alone, everywhere.** A definition is written once and read on every
  operating system, so its paths use one separator, as Git pathspecs, npm
  package `exports` and our own scope globs do, where `\` escapes the character
  after it. Reading `\` as a separator on some systems and not others would let
  one definition name different files on Windows and elsewhere; refusing it,
  with an error that says to use `/`, makes the mistake plain instead.
- **Never through a link.** A link inside the repository can point anywhere, so
  a path that stays in the repository by its text still leaves it if a component
  is a link.

## Implications

- The Rust SDK's `project_path` (which also refuses a NUL byte) and the reads in
  0073 are the reference, once `project_path` refuses `\` as below; the
  conformance suite checks every SDK against them, with a link that leaves the
  checkout among its cases.
- Refusing `\` changes every SDK's declared-path resolver, the CLI's definition
  checks and the shared paths conformance family, including the Rust SDK's
  `project_path`, which today reads `\` as a separator on Windows only. That
  work follows in its own change after 0.15.
- Only paths a definition declares are held to `/`. A path a tool recorded in a
  file the extractor reads (a build's output, an exported manifest) keeps
  accepting both separators, as that tool wrote it.
- A declared path that resolves inside the repository but doesn't exist stays a
  missing input, as before.

## Rejected alternatives

- Each SDK following its language's own path library: they differ on `..`
  through a link, on `\`, and on absolute paths, so one definition would read
  different files in different languages.
- Accepting `\` as a separator as well as `/`: Git pathspecs, npm `exports` and
  our scope globs read `\` as an escape, so the same text would mean different
  things in a definition and in the tools beside it, and a definition written on
  Windows would only work there if every SDK matched Windows' rules exactly.
- Refusing any `..`: a project couldn't name files it shares with its siblings.
- Reporting a path outside the repository as absent: an input that can never be
  read is a mistake in the definition, and saying so is clearer than silence.
