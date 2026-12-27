---
id: '0085'
title: "Every built-in that reads an ecosystem's source or runs its toolchain moves to that ecosystem's SDK, without waiting for demand"
status: accepted
date: 2026-12-26
kind: decision
supersedes: []
superseded_by: []
keywords:
  - demand
  - as demand shows
  - by demand
  - wait for demand
  - demand decides
  - deferral
  - defer
  - deferred
  - later
  - order of work
  - move out
  - moving out
  - ecosystem SDK
  - language SDK
  - Ruby SDK
  - Elixir SDK
  - PHP SDK
  - Swift SDK
  - Ruby
  - Elixir
  - PHP
  - Swift
  - Rails
  - Phoenix
  - Laravel
  - Ecto
  - ActiveRecord
  - Active Record
  - rails-routes
  - rails-schema
  - phoenix-routes
  - ecto-schema
  - laravel-routes
  - laravel-schema
  - php-public-api
  - swift-public-api
  - aspire-app-model
  - nestjs-routes
  - drizzle-schema
  - Rust source reader
  - Rust reader
  - contributors
  - contributions
  - contribution
  - new built-in
  - evaluator
  - routing helper
paths:
  - "packages/extractors/rails-routes/**"
  - "packages/extractors/rails-routing/**"
  - "packages/extractors/rails-schema/**"
  - "packages/extractors/active-record/**"
  - "packages/extractors/ruby-support/**"
  - "packages/extractors/phoenix-routes/**"
  - "packages/extractors/phoenix-routing/**"
  - "packages/extractors/ecto-schema/**"
  - "packages/extractors/ecto/**"
  - "packages/extractors/elixir-support/**"
  - "packages/extractors/laravel-routes/**"
  - "packages/extractors/laravel-routing/**"
  - "packages/extractors/laravel-schema/**"
  - "packages/extractors/laravel-database/**"
  - "packages/extractors/php-public-api/**"
  - "packages/extractors/php-api/**"
  - "packages/extractors/php-support/**"
  - "packages/extractors/swift-public-api/**"
  - "packages/extractors/swift-api/**"
  - "packages/extractors/swift-support/**"
  - "packages/extractors/aspire-app-model/**"
  - "packages/extractors/aspire/**"
  - "packages/extractors/nestjs-routes/**"
  - "packages/extractors/nestjs-routing/**"
  - "packages/extractors/drizzle-schema/**"
  - "packages/extractors/drizzle/**"
  - docs/design/proposals/extractor-sdks.md
  - docs/guides/contribute-a-built-in-extractor.md
  - docs/guides/write-an-extractor.md
links:
  - "https://github.com/githubnext/projections/issues/1787"
  - docs/design/proposals/extractor-sdks.md
  - docs/guides/contribute-a-built-in-extractor.md
  - ".decisions/0017-correctness-over-zero-setup.md"
  - ".decisions/0018-integrations-as-extractors.md"
  - ".decisions/0021-built-ins-from-public-parts.md"
  - ".decisions/0048-deprecation-optional-before-1-0.md"
  - ".decisions/0062-prisma-8-contract-in-prisma-schema.md"
  - ".decisions/0067-built-ins-move-to-their-ecosystem-runtime.md"
  - "https://github.com/githubnext/projections/pull/1803"
  - "https://github.com/githubnext/projections/pull/1842"
---

# Every built-in that reads an ecosystem's source or runs its toolchain moves to that ecosystem's SDK, without waiting for demand

## Decision

Every built-in that reads a code ecosystem's source or runs its toolchain moves
to an extractor on that ecosystem's SDK, and none waits for demand to show
first. The Ruby, Elixir, PHP and Swift SDKs start now, so these eight built-ins
move to them: `rails-routes` and `rails-schema` (Ruby), `phoenix-routes` and
`ecto-schema` (Elixir), `laravel-routes`, `laravel-schema` and `php-public-api`
(PHP), and `swift-public-api` (Swift). `aspire-app-model` (C#), `nestjs-routes`
(TypeScript) and `drizzle-schema` (TypeScript,
[#1842](https://github.com/githubnext/projections/pull/1842)) move too.

This amends the plan in
[the extractor SDKs proposal](../docs/design/proposals/extractor-sdks.md), which
ordered the moves after Java by demand (issues, discussions, contributors,
trials) and said the Ruby, Elixir and Aspire moves would wait for it. No record
stated that deferral, so this supersedes none.

## Why

- **Contributors copy what the repository shows them.** The owner's words: "when
  people are opening pull requests with their contributions, they're going to
  contribute however the repository seems to encourage them to contribute ... if
  we leave half of them behind then we risk ending up with contributor
  contributions that we then reject because they don't align to our longer term
  architecture, which the customer had little way of knowing".
- **Waiting for demand gets the order backwards.** Demand arrives as pull
  requests, and a pull request follows the code it sits beside. If Ruby, Elixir,
  PHP and Swift integrations stay as Rust source readers until someone asks, the
  first people who ask will have extended those Rust readers, which is work we
  would then have to turn down or port.
- **It's why the TypeScript, Go, .NET, Java and Python built-ins are being
  rewritten.** The point of moving them is a model teams and contributors write
  code to ([0018](0018-integrations-as-extractors.md),
  [0067](0067-built-ins-move-to-their-ecosystem-runtime.md)). Leaving four
  ecosystems on the old model teaches the old model.

## Implications

- **The route built-ins need a staged evaluator boundary first.** Today the
  `rails-routing` and `phoenix-routing` libraries evaluate a team's routing
  helpers (a `Method` or a `Macro`) inside their Rust evaluator. Before
  `rails-routes` and `phoenix-routes` move, the evaluator needs a boundary at
  which a helper written in Ruby or Elixir takes part as a stage, so a team's
  helper is code in its own language.
- **What stays in Rust, by design.** `rust-public-api` (Rust is its ecosystem's
  language), `graphql-schema` and `sql-schema`, the configuration built-ins, the
  `*-dependencies` built-ins and the repository built-ins read language-neutral
  formats, lockfiles or the repository itself
  ([0048](0048-deprecation-optional-before-1-0.md)). `prisma-schema` stays
  bundled in Rust, reading a Prisma 8 project's committed `contract.json`
  ([0062](0062-prisma-8-contract-in-prisma-schema.md),
  [#1803](https://github.com/githubnext/projections/pull/1803)).
- **New and changed extractors for these ecosystems target their SDK.** A
  contributor adding or changing an extractor for Ruby, Elixir, PHP or Swift
  writes it on that ecosystem's SDK, not as a new Rust source reader, and opens
  an issue first while the SDK isn't released. The contribution guides say so.
- **The moves follow
  [0067](0067-built-ins-move-to-their-ecosystem-runtime.md).** Each moved
  built-in needs its ecosystem's runtime on `PATH`, the CLI bundles it until its
  packages publish, and its Rust library is removed in the release that ships
  its extractor, one built-in at a time.

## Rejected alternatives

- Moving the remaining ecosystems as demand shows: contributions in the meantime
  follow the Rust readers that are there, and we'd reject work its authors had
  little way of knowing was off course.
- Moving only the built-ins that need code conventions regularly
  (`rails-routes`, `phoenix-routes`, `laravel-routes`) and leaving schemas and
  public APIs in Rust: the repository would still show two models for one
  ecosystem, and 0067 already moves built-ins whose conventions are only
  options.
- Freezing the Rust readers without moving them: they'd still be the only
  example a contributor finds for those ecosystems.
