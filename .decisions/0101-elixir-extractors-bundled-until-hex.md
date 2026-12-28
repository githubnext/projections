---
id: '0101'
title: "Interim: the CLI bundles the Elixir extractors, in Elixir, until they publish to hex.pm"
status: accepted
date: 2026-12-28
kind: decision
supersedes: []
superseded_by: []
keywords:
  - interim
  - exception
  - bundled
  - bundle
  - Elixir
  - Erlang
  - OTP
  - Hex
  - hex.pm
  - ecto-schema
  - phoenix-routes
  - Projections.Ecto
  - githubnext_projections_ecto
  - Projections.Phoenix
  - githubnext_projections_phoenix
  - Projections.Elixir
  - githubnext_projections_elixir
  - program
  - bridge
  - Rust crate
  - machine Elixir
  - link-free copy
paths:
  - "packages/extractors/elixir-support/**"
  - "packages/extractors/ecto-schema/**"
  - "packages/extractors/phoenix-routes/**"
  - "packages/extractors/sdk-elixir/cmd/**"
  - "packages/extractors/sdk-elixir/ecto/**"
  - "packages/extractors/sdk-elixir/phoenix/**"
  - "packages/extractors/sdk-elixir/elixir/**"
  - "packages/cli/build.rs"
links:
  - ".decisions/0030-bundled-extractors.md"
  - ".decisions/0018-integrations-as-extractors.md"
  - ".decisions/0061-python-extractors-bundled-until-pypi.md"
  - ".decisions/0072-runner-gives-a-link-free-copy.md"
  - ".decisions/0087-elixir-sdk-elixir-and-otp-alone.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - docs/design/proposals/extractor-sdks.md
---

# Interim: the CLI bundles the Elixir extractors, in Elixir, until they publish to hex.pm

## Decision

Until the Elixir extractors' libraries publish to hex.pm, the CLI keeps shipping
`ecto-schema`, and `phoenix-routes` after it, as each moves to Elixir, one at a
time: each one's Rust crate then describes it and runs its program
(`packages/extractors/sdk-elixir/cmd/<id>/main.exs`) with the machine's Elixir
1.16 or newer on Erlang/OTP 25 or newer. The CLI embeds the program, the Elixir
SDK's sources and the library's (`helpers/elixir-extractors`), and the machine's
Elixir compiles them in memory before each run, writing nothing. This is a
temporary exception to [0030](0030-bundled-extractors.md), as
[0061](0061-python-extractors-bundled-until-pypi.md) is for Python. It ends when
the libraries publish to hex.pm: then the extractors move out as packages a team
depends on ([0018](0018-integrations-as-extractors.md)), and the bridge is
deleted.

The Ecto built-in's library is the Hex package `githubnext_projections_ecto`,
its modules under `Projections.Ecto`, and the Phoenix built-in's is
`githubnext_projections_phoenix`, its modules under `Projections.Phoenix`. The
reader of Elixir source the Elixir built-ins share is the package
`githubnext_projections_elixir`, its modules under `Projections.Elixir`.

## Why

- **Nothing to build, nothing to match.** Elixir compiles a library from source
  in under a second, so the CLI ships source rather than bytecode compiled by
  one Elixir and one OTP. Bytecode loads only on the OTP it was built for or a
  newer one, and calls into the Elixir standard library of the Elixir that built
  it; source compiled by the machine's Elixir runs on any it supports.
- **Byte-identical output.** Moving the extractors to Elixir now, behind the
  same definitions, lets their libraries and public stages ship without changing
  anyone's definition twice.

## Implications

- The Rust-to-Elixir bridge stays thin and is marked interim in code
  (`elixir-support`'s `program`, each crate's call to it, the CLI's
  `helpers/elixir-extractors`), so it can be deleted at the switch.
- The program runs with the machine's Elixir (`elixir` on `PATH`), never one the
  examined repository holds, in a directory of its own, without the variables
  that load code into the VM before it (`ERL_LIBS`, `ERL_AFLAGS`, `ERL_FLAGS`,
  `ERL_ZFLAGS`, `ELIXIR_ERL_OPTIONS`, `ERL_COMPILER_OPTIONS`). It reads the
  sources as text through the SDK, so it needs no `--trust`
  ([0092](0092-built-ins-may-require-ecosystem-runtimes.md)).
- Erlang can't open a file without following a link at some component of its
  path ([0087](0087-elixir-sdk-elixir-and-otp-alone.md)), so an Elixir built-in
  reads a revision on disk from the copy with no links in it that the runner
  makes ([0072](0072-runner-gives-a-link-free-copy.md)), on every operating
  system: the catalog declares it, and the copy adds no limitation unless it
  left a link or special file out.
- A revision with nothing the library would read is absent without Elixir: the
  crate says so itself, and a test holds it to the library's extraction.
- The libraries read Elixir with a port of the Rust reader they replace, never
  `Code.string_to_quoted`, so a revision reads the same whichever Elixir runs
  the program, and the reader's errors are the same words.
- Each Rust Elixir duplicate is removed in the release its Elixir extractor
  ships: `ecto` with `ecto-schema`'s, and `elixir-support`'s reader with
  `phoenix-routes`'.

## Rejected alternatives

- Moving them out as packages now: there's no registry to publish them to yet,
  and every team would change its definitions before the packages exist.
- Shipping bytecode compiled at release: it would tie every run to the Elixir
  and OTP of the release build, or need one build per supported pair.
- Reading with Elixir's own parser (`Code.string_to_quoted`): its result changes
  between Elixir versions, so one revision could read differently on two
  machines, and its errors aren't the reader's.
