---
id: '0032'
title: Extractors get the machine, not the user
status: accepted
date: 2026-12-19
kind: principle
supersedes: []
superseded_by: []
keywords:
  - environment
  - environment variables
  - extractor environment
  - execution.environment
  - grant
  - granted variables
  - default environment
  - base environment
  - PATH
  - SystemRoot
  - SystemDrive
  - ProgramFiles
  - ProgramFiles(x86)
  - ProgramData
  - APPDATA
  - LOCALAPPDATA
  - HOME
  - USERPROFILE
  - XDG
  - profile
  - per-user
  - machine-wide
  - scratch
  - stand-in
  - Windows
  - NuGet
  - dotnet
  - credentials
  - secrets
  - toolchain
paths:
  - packages/cli/src/runtime/mod.rs
  - packages/cli/src/runtime/temporary.rs
  - packages/extractors/sdk/src/context.rs
  - packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Processes/Request.Processes.cs
  - packages/extractors/dotnet-support/src/toolchain.rs
  - docs/contracts/extractors.md
  - docs/runner/execution.md
links:
  - docs/contracts/extractors.md
  - 'https://github.com/githubnext/projections/issues/1407'
---

# Extractors get the machine, not the user

## Decision

By default an extractor's environment holds what it needs to find and run
programs on its operating system: values that are the same for every user of the
machine and reveal nothing about any of them (`PATH`, system and program
locations such as `SystemRoot` and `ProgramFiles`, a fixed locale and time
zone). Per-user locations (the home or profile directory, `APPDATA`,
`LOCALAPPDATA`, configuration and cache directories) get a scratch stand-in or
nothing, unless the definition grants the real one. Secrets and other personal
values are passed only when granted, never by default.

The test for a new variable: is it the same for any user of this machine, and
does it reveal nothing about them? If yes, pass it by default. If no, give it a
scratch stand-in or leave it out, and let a definition grant it.

Every supported toolchain works on every supported operating system with the
default environment, tested in CI. A tool that fails for want of a machine-wide
variable is our bug.

## Why

Toolchains read where the machine keeps programs and shared data from the
environment, and fail without it: NuGet on .NET fails every restore on Windows
without `ProgramFiles` and `APPDATA`. Machine-wide values tell an extractor
nothing about its user, so passing them costs nothing. The user's own
directories hold their configuration and credentials, such as NuGet feed tokens,
which an extractor should read only when its definition asks for them.

## Implications

- The runner passes the machine's variables to every extractor, built-in or
  custom, and the extractor SDKs pass them on to the tools an extractor runs.
- A stand-in is added for a per-user location only where a supported toolchain
  needs one to work, as NuGet needs `APPDATA` on Windows.
- A grantable name follows the operating system's own names, such as
  `ProgramFiles(x86)`.

## Rejected alternatives

- Passing the user's profile directories by default: it exposes credentials,
  such as NuGet feed tokens, to extractors that don't need them.
- A minimal environment, with definitions granting machine variables: it breaks
  tools out of the box and protects nothing, and `ProgramFiles(x86)` couldn't
  even be granted.
- Allowlists per toolchain only: they are inconsistent, and every new toolchain
  asks the question again.
