# Contribute a built-in extractor

A built-in extractor ships inside the `projections` executable and describes
what a framework, format or tool means for everyone who uses it: the tables an
ORM's schema declares, the routes a web framework registers, the packages a
lockfile resolves. This page is for anyone who wants to add one. It explains
what makes a good built-in, and lists what a pull request needs before it can
merge.

If you only need Projections to understand your own codebase, you don't need a
built-in: [write your first extractor](first-extractor.md) instead. It runs
through the same protocol, and you can start today.

## Is it a built-in?

A built-in fits when the thing it reads is defined by a public framework, format
or tool, and many unrelated repositories would get the same answer from it. A
team's own conventions don't belong in a built-in, even when the team uses a
popular framework: a helper that wraps the router, an annotation that names an
owner, a naming rule for tables. Those go on top of a built-in, in one of the
[customization tiers](#where-conventions-go) below, so a built-in stays useful
to everyone and a team never has to fork it.

## Projections runs last

Projections is meant to run at the end of a CI job, after everything else: the
dependencies are installed, the project is built and its tests have run. The job
that built and tested a commit projects that same commit, in place, and its
projections may use that job's build, lint and test output and its environment
([AGENTS.md](../../AGENTS.md#invariants)). That is the intended way to use it,
not a constraint to work around. So a built-in can rely on the project's
installed tools and dependencies, its built code and its test output, and should
use them whenever they give the more definitive answer.

When something it needs isn't there, such as a package that should have been
installed, Projections ran too early in the pipeline. The error should say so:
name what's missing and say to run the projection after the step that provides
it.

## Step one: find the source of truth

Correctness comes first. An extraction that is subtly wrong is worse than none,
because a reviewer trusts what a projection shows them. So before you design
anything, find what the ecosystem itself treats as authoritative, and read that.
In order of preference:

1. **What the ecosystem already produced.** Lockfiles, schema dumps, committed
   snapshots and published schema files (`Gemfile.lock`, Rails' `schema.rb`, a
   GraphQL SDL file) were written by the ecosystem's own tools, and so were the
   build and test output the CI job left behind (a SCIP index, OpenRewrite's
   data tables, a Terraform plan). Reading them is exact.
2. **The ecosystem's own computation.** When nothing like that exists, run what
   the ecosystem runs: its compiler, its CLI, or its library's API, using the
   project's own installed toolchain and dependencies. That may mean a helper in
   another language, such as the Go programs behind `go-public-api`, the .NET
   helper behind `efcore-schema` or the Python helper behind `django-schema`.
   Running real project code is expected, not a cost to avoid: it happens behind
   the [trust gate](#trust), which exists for exactly this.
3. **Your own reading of the source.** Parse files yourself, or replay what a
   tool would do, only when neither of the above is available or reliable.
   Record the reason in the extractor's README as a deliberate exception, and
   list what it can't see under **Limitations** on its page.
   [The extractors README](../../packages/extractors/README.md#runtime-requirements)
   records the exceptions so far: `prisma-schema` parses schemas itself because
   Prisma has no stable public API for them, and `rails-schema` reads
   `db/schema.rb` rather than booting the application, so every revision can be
   extracted without its gems.

Some points to keep in mind:

- **Reimplementing a tool is where subtle errors come from.** Replaying an ORM's
  migration files, resolving version ranges or evaluating a framework's routing
  macros in your own code means matching every edge case the real tool handles.
  If the tool can compute the answer for you, prefer that.
- **Ask upstream.** If a tool computes what you need but doesn't expose it, ask
  its maintainers. They are often glad to add a function that returns the model,
  and the built-in can call it instead of rebuilding it.
- **Offer more than one source when users need them.** `django-schema` loads the
  application by default, which needs `--trust`, and reads a pre-exported
  `snapshot` without it. Say in the input's description which mode needs trust.
- **Never fall back to a guess.** When the authoritative source fails (a missing
  toolchain, a compile error, an unknown file version), fail with a clear error.
  Don't quietly return an approximation or an empty extraction.

## Deterministic by default, explicit when not

The same revision gives the same extraction, in the same order. That's what lets
a comparison show real changes rather than noise. The baseline: sort every
collection by a stable key, and never read the clock, random numbers, the
network (outside a [declared live mode](#no-network-by-default)) or anything in
the environment that doesn't describe the code. `projections check` reruns an
extraction and warns, naming what varied, and CI holds built-ins to it with
`--strict-determinism`.

Where something legitimately isn't fixed by the files alone, say so explicitly
rather than hiding it or dropping it. Each mechanism has its contract:

- **The determinism class.** A built-in's descriptor declares `pure` (only the
  files), `environmental` (also the toolchain and installed dependencies) or
  `observed` (timings and other varying data), as a definition's
  `execution.determinism` does
  ([determinism and authority](../models/domain-model/extension-points.md#determinism-and-authority)).
- **Volatile data.** Data that genuinely varies between runs, such as a test's
  duration or a benchmark's mean, is declared `volatile`, with a tolerance, so a
  comparison treats variation within it as unchanged
  ([volatile data](../contracts/extractions.md#volatile-data)).
- **Generated values.** Text a model writes, such as a summary, is marked
  generated with the basis it was written from, so a comparison judges it by
  that basis rather than by its wording
  ([generated values](../contracts/extractions.md#generated-values), and
  [the design](../design/generated-values.md)).

## Where conventions go

Teams customize a built-in at the lowest tier that can say what they mean.
[Decomposable built-ins](../design/decomposable-built-ins.md) is the rule, and
the
[extractor SDKs proposal](../design/proposals/extractor-sdks.md#conventions-in-three-tiers)
plans the tiers in full:

<!-- prettier-ignore -->
| Tier | What a team writes | Needs `--trust` | Today |
|---|---|---|---|
| 1. Configuration | The built-in's `inputs` in a projection definition, such as `openapi-spec`'s `extensions` | No | Available. Each built-in declares its own inputs |
| 2. CEL hooks | A [CEL](https://cel.dev) expression for what a table can't say: a computed name, a condition | No | Planned in the proposal; not yet available to extractors |
| 3. Code | A custom extractor that composes the built-in's public library with a pass of its own | Yes | Available for every decomposed built-in |

For a contributor, that means:

- **Tier 3 must work from your first pull request.** The built-in is a thin
  composition of a public, typed library, and a team adds a convention with a
  small pass on top: no forking, patching, swapping a helper or setting an
  environment variable. `npm run check:built-ins` enforces it (see
  [the anatomy](#the-library-and-its-passes) below).
- **An input is only sugar over a pass.** Add inputs for the common cases, but
  each one builds a pass a team could also write. Static configuration can't
  express every real convention, so it is never the only way in.
- **A team that needs facts you already gathered shouldn't have to parse
  again.** Expose them from the library, so a convention reads them instead.

A custom extractor can also add facts to a built-in's finished items without its
library, by declaring it upstream
([extractor composition](../design/extractor-composition.md)). That suits
enrichment; a convention that changes what the built-in reaches needs the
library.

## Language and layout

Every built-in's entry is a Rust crate under `packages/extractors/`. Look at
`sql-schema`, `graphql-schema`, `prisma-schema` and `rails-schema` as models:

<!-- prettier-ignore -->
| Path | Holds |
|---|---|
| `packages/extractors/<id>/` | The built-in itself, crate `projections-extractor-<id>`: `src/lib.rs` (its descriptor, trust rule, relevance and `collect`), `README.md` and `tests/` with `tests/fixtures/` |
| Its public library | The reader, the model, the named passes and the default composition, with an extension conformance test: a Rust crate under `packages/extractors/<library>/` (with `tests/extend.rs`), a Go package in the [Go SDK module](../../packages/extractors/sdk-go/README.md), or an export of `@githubnext/projections-sdk` |
| `packages/extractors/<id>/helper/`, or a shared `*-support` crate | A program in the ecosystem's language, when the source of truth is the ecosystem's runtime |
| `.built-ins/extractors/<id>.yaml` | Its declaration: library, entry, composition and conformance test |

The rules for each part:

- **The entry imports only its library and the public SDKs.** It is at most 300
  lines of code. Extractors depend on the
  [extractor SDK](../../packages/extractors/sdk/README.md), never on the CLI,
  the runner or the Engine (`npm run check:boundaries`).
- **Logic that needs the ecosystem's runtime lives in the ecosystem's
  language.** Go built-ins run programs in the
  [Go SDK module](../../packages/extractors/sdk-go/README.md), TypeScript ones
  the Node helper in
  [`typescript-support`](../../packages/extractors/typescript-support/README.md),
  .NET ones the helper in
  [`dotnet-support`](../../packages/extractors/dotnet-support/README.md). Reuse
  the existing support crate for your ecosystem rather than adding a second one.
  A built-in that reads files without the ecosystem's toolchain keeps its core
  in Rust.
- **Helpers ship inside the executable.** They use only the ecosystem's standard
  library and the project's own installed packages, and never download anything
  while extracting
  ([embedded helpers](../../packages/extractors/README.md#embedded-helpers)).
- **Files stay readable.** Hand-written files keep to
  [the file standards](../maintainers/file-standards.md): at most 500 lines of
  code, a complexity of 60 and 50,000 bytes each. Split a large reader into
  modules, as `sql-ddl/src/apply/` does. Put sizes and limits in named constants
  (`sql-ddl/src/constants.rs`), and write decisions as named rules rather than
  nested conditionals; lint enforces both in TypeScript.
- **Code is OS-neutral.** `npm run check:portability` flags shells, POSIX-only
  paths and launchers.

### The library and its passes

[Decomposable built-ins](../design/decomposable-built-ins.md#checklist-for-a-new-or-changed-built-in)
has the full checklist. In short:

- The library's core utilities load, parse and resolve, and return typed facts.
  They never decide what the extraction draws.
- Each step that shapes the extraction is a named pass, so an extension can put
  its own before or after it, or replace it.
- The built-in is the library's default composition, for example
  `collect(cx, defaults())` in `sql-schema/src/lib.rs`.
- A conformance test composes a sample convention on top of the default
  composition through the library alone (`sql-ddl/tests/extend.rs`).
- The library's README has an `## Extending` section with a complete, working
  example.

### The descriptor

`descriptor()` in `src/lib.rs` tells the CLI, `explore` and the docs about the
built-in ([`descriptor.rs`](../../packages/extractors/sdk/src/descriptor.rs)):

<!-- prettier-ignore -->
| Field | Set it to |
|---|---|
| `id` | A kebab-case name for what it reads: `<framework>-<thing>`, such as `prisma-schema` or `laravel-routes` |
| `schema`, `renderer` | The domain schema it writes and the built-in renderer that draws it (see [schema](#schema-and-identity)) |
| `trust` | `Trust::None` when it only reads files; `Trust::WhenExecutingTools` when it can run a tool or project code |
| `access` | `Access::Files` when it reads only through the context, which lets the runner serve files from Git objects; `Access::Checkout` when a tool needs a directory |
| `determinism` | `Pure` when its output is a function of the files alone; `Environmental` when the toolchain or installed packages matter |
| `inputs` | Each input's name and a description that says its default |
| `detects` | Globs whose files mean it may apply, so `projections explore` can propose it |

Beside the descriptor, `requires_trust(inputs)` answers whether these inputs run
anything, `relevance(inputs)` names the files whose changes may change the
output, and `programs(inputs)` names the tools it runs, so `projections doctor`
and `explore` can say when one is missing.

## Schema and identity

### Reuse a domain schema

Write an existing domain schema whenever one fits, so the built-in renderer and
comparator for it work with no new code. The
[schema guide](schemas.md#extraction-schema) lists them: `database/v0` for
databases and data models, `api/v0` for public interfaces and routes, `graph/v0`
for dependencies, `architecture/v0` for components and infrastructure, `dag/v0`
for pipelines, `metrics/v0` for measurements. For a kind of system that
`architecture/v0` already covers but whose conventions need typing, a vocabulary
over it may fit, such as `dependency-injection/v0`
([shared models](../README.md#shared-models)).

Follow what the schema's other extractors do. Every `database/v0` built-in puts
the declared type in a column's `data.type` and the native database type, when
known, in `data.databaseType`; read two siblings before choosing a field name.
The [schema reference](../reference/schemas/README.md) lists the typed fields.
Everything else in `data` is free-form, but it is still compared, so keep it
deterministic.

### Propose a new schema

When no schema fits, propose one in an issue before writing the extractor. Say
what the entities and relationships are, which `data` fields a renderer would
read, and why an existing schema or vocabulary can't hold them. A model page
such as [one model for infrastructure](../models/infrastructure-model.md) shows
the depth to aim for. A new schema touches several places: its typed rules in
[`domains.ts`](../../packages/schemas/src/domains.ts), the Engine's rule table
that must equal them, the generated JSON Schema, a model page and usually a
renderer. Schemas evolve only additively within a major version, so the first
version needs care.

### Stable IDs

The default comparator matches items by ID, so IDs decide whether a change reads
as a modification or as a removal and an addition:

- **Name the thing itself**, such as `table:orders` or `package:@acme/auth`,
  never its position, version, line number or a value that changes with
  unrelated edits. Locations belong in `evidence`, which the comparator ignores.
- **Prefix each kind** (`table:`, `route:`, `func:`) and document the prefixes
  in the README, so items an extension adds never collide with the built-in's.
- **Declare renames only when the source declares them.** When the ecosystem
  records a rename, such as Terraform's `moved` blocks, put the old ID in the
  item's `previousIds` (see [extraction identity](../contracts/extractions.md)).
  Never infer a rename from similar names or contents. When the source can't
  tell, the rename shows as a removal and an addition: say so under
  **Limitations**.

## Running safely and reproducibly

### Trust

Built-ins that only read files run without `--trust`, because their code ships
in the executable. A built-in that runs the project's toolchain runs repository
code, so it requires `--trust`, like any custom extractor
([security architecture](security.md#layer-2-repository-code-runs-only-with-explicit-trust)).
Declare it honestly: `Trust::WhenExecutingTools`, with `requires_trust` true for
every input combination that runs something. Tools run without a shell, and only
see the environment variables the definition grants.

### Determinism

Every built-in follows
[deterministic by default, explicit when not](#deterministic-by-default-explicit-when-not).
Declare its class truthfully: `Pure` only when the files alone decide the
output, since a pure extraction is cached by Git tree and reused forever. Keep
absolute paths and temporary directories out of the output too.

### No network by default

A new built-in reads nothing from the network by default. It reads the
dependencies the project already installed, not a registry's latest, and its
helpers never download anything. Its tests run offline. If the ecosystem's tool
would fetch something, run it in a mode that doesn't. When what it would fetch
isn't installed, fail with a message that names it and says to run the
projection after the project's install step.

Some answers only a live service has: `azure-what-if`'s `templateFile` mode asks
Azure what a deployment would change. A mode like that runs only with `--trust`,
says in its input's description that it contacts the service, and sits beside a
mode that reads a saved result instead
([its page](../builtins/extractors/azure-what-if.md)).

### Caches and limits

The runner gives every extractor Projections' Go build cache in `GOCACHE` and a
Cargo target directory in `CARGO_TARGET_DIR`, and unpacks embedded helpers into
a verified per-user cache ([caches](../runner/caches.md)). The per-projection
[extractor cache](../runner/caches.md#extractor-caches)
(`PROJECTIONS_EXTRACTOR_CACHE`) is for custom extractors; built-ins get none. A
definition's `execution.timeoutMs` covers the extractor and every tool it runs,
and an extraction's size is capped
([extraction size](../runner/execution.md#extraction-size)). A built-in that
compiles the project or runs a slow tool needs a larger default timeout: set it
in its entry in the catalog's `registry!`
([`catalog/src/lib.rs`](../../packages/extractors/catalog/src/lib.rs)), which
applies whenever a definition sets no `execution.timeoutMs`, sized for a first
run on a cold cache.

### Failures, warnings and diagnostics

- **Fail clearly.** Report one failure whose summary says what went wrong in a
  line, and whose first diagnostic names the file, line and the tool's code
  where known
  ([failures and warnings](../contracts/extractors.md#failures-and-warnings)).
  Say what to do about it: which input to set, or which step (an install, a
  build) the projection has to run after.
- **Warn about what you skipped.** A statement it couldn't read, a file outside
  what it supports: warn with `Context::warn` (at most 20 warnings) rather than
  failing the extraction or dropping it silently.
- **Report an absent subject.** At a revision without what the projection
  describes, emit an absent extraction through the SDK's subject checks rather
  than failing
  ([an absent subject](../contracts/extractors.md#an-absent-subject)).

## Discovery

`projections explore` proposes built-ins for a repository. Give yours:

- `detects` globs in its descriptor;
- exactly one explore policy in
  [`policies.rs`](../../packages/cli/src/explore/policies.rs), which every
  catalogued built-in needs or the CLI doesn't compile:
  `Policy::template("<id>")` proposes it wherever its `detects` globs match,
  `Policy::undiscoverable` never proposes it, and a module of its own in
  `packages/cli/src/explore/` decides when matching a glob isn't enough (as
  `graphql.rs` keeps only files that define a schema);
- candidacy rules exported from its crate and listed in
  [`candidacy.rs`](../../packages/extractors/catalog/src/candidacy.rs), so
  explore calls the extractor's own rules rather than restating them;
- `template_inputs` that a new definition starts from.

Register it in the [catalog](../../packages/extractors/catalog/README.md)'s
`registry!` list, which sets the order `projections extractor list` shows.

## Tests

### Fixtures

Fixtures are small synthetic projects under `tests/fixtures/`, written for the
test. Never copy files from a real project, open source or not: fixtures carry
the repository's license, and must hold no third-party code, credentials or
machine state ([invariants](../../CONTRIBUTING.md#invariants)). Name things in
them generically (a storefront, a billing service), and put a project at two
revisions (`v1/` and `v2/`) so a comparison exercises each kind of change.

### What the tests cover

- **Golden output.** A `tests/output.rs` that pins, byte for byte, the
  extraction (or failure) and the diagnostics for every fixture, every input and
  every error the extractor reports, as `sql-schema`'s does.
  `PROJECTIONS_UPDATE_GOLDEN=1` rewrites the goldens; review each difference.
- **Focused tests** for each rule the reader applies, in the extractor's or the
  library's tests.
- **The conformance test** in the library, composing a sample convention.
- **The renderer scenario.** Add a before-and-after scenario for the renderer
  that draws it, in that renderer's `scenarios.json`
  ([scenarios](../contracts/scenarios.md)), whose fixtures are your extractor's
  own output, pinned by a test (as
  `the_database_renderer_scenario_is_this_extractor_s_output` in
  `sql-schema/tests/schema.rs` does).
- **The shared suites.** Add the built-in to the suites that run every built-in:
  `packages/cli/tests/first_party.rs` (it runs identically as a custom command),
  `packages/extractors/catalog/tests/presence.rs` (it reports presence), the
  missing-input case in `packages/cli/tests/extractors.rs`, and the extractor
  list in `packages/cli/test/cli.test.mjs`.
- **Native tests**, when it runs a toolchain. Ordinary tests never run ecosystem
  tools. An opt-in native suite does, and fails rather than skips when a tool is
  missing ([runner coverage](../maintainers/runner-coverage.md)).

No line or branch coverage threshold applies to extractor crates today. The
built-in rules comparators do have one: if your change adds rules to one, such
as `api-compatibility`, it keeps that comparator's 100% coverage.

### Running them

```sh
npm run tools -- check --fast
npm run tools -- test projections-extractor-<id>
npm run tools -- test projections-extractor-<library>
npm run check:built-ins
```

Then `npm run tools -- check --affected` and `npm run tools -- test --affected`
before you ask for review.

## Documentation

- **A page per built-in** at `docs/builtins/extractors/<id>.md`, for people
  using it, in the section order
  [writing a page](../builtins/README.md#writing-a-page) gives.
  `npm run docs:generate` fills its generated blocks and the reference pages;
  `npm run docs:check` fails when a built-in has no page.
- **READMEs.** The crate's README says what it reads, what the extraction
  contains, the ID prefixes, how to extend it and how to run its tests. The
  library's README has the `## Extending` section.
- **Verification notes.** A line for it in
  [runner coverage](../maintainers/runner-coverage.md#preserved-adapter-capabilities)
  saying what its fixtures cover.
- **Related pages.** Link it from its renderer's page, such as
  `docs/builtins/renderers/database.md`.
- **A changelog fragment** in the `built-ins` section
  ([changelog fragments](../../changelog.d/README.md)).

## Proposing one

1. **Open an issue** with the
   [feature request form](https://github.com/githubnext/projections/issues/new?template=feature_request.yml)
   before you write much code. Say what users would see, where the
   [source of truth](#step-one-find-the-source-of-truth) is and why, which
   schema it writes (or the schema you propose), its inputs and ID scheme, and
   whether it needs `--trust`.
2. **Open a draft pull request early**, even with a single fixture, so direction
   can be settled before the details.
3. **Describe it in the pull request.** Follow the
   [pull request template](../../.github/pull_request_template.md), and include
   an invented example of a team adding a house convention on top, such as
   reading an `@owner` comment into each table's data.
4. **Answer review.** Maintainers request an automated GitHub Copilot code
   review as well as their own; answer its comments as you would a person's.

## Acceptance checklist

A pull request that adds a built-in extractor merges when it has:

- [ ] A source of truth that is the ecosystem's own (what it already produced,
      or its tool run with the project's installed toolchain), or a README
      section explaining why it reads the source itself and what that misses.
- [ ] Errors for anything missing from the CI job (an install, a build) that say
      the projection ran too early, and what it needs to run after.
- [ ] A Rust entry crate and a public, typed library (a Rust crate, a Go SDK
      package or an SDK export), with a helper in the ecosystem's language only
      where its runtime is the source of truth.
- [ ] A decomposable design: named passes, a default composition, a conformance
      test, an `## Extending` README section and its `.built-ins/` declaration
      (`npm run check:built-ins` passes).
- [ ] Inputs that are sugar over passes, each with a description and default.
- [ ] An existing domain schema, or a new one agreed in an issue first.
- [ ] Stable, prefixed IDs; `previousIds` only for declared renames.
- [ ] A truthful descriptor: trust, access, determinism, detection, relevance
      and the programs it runs.
- [ ] Deterministic output, with anything that varies declared (its determinism
      class, `volatile` data, generated values); no network access by default
      and no silent fallbacks: clear failures, warnings for what it skipped and
      an absent extraction for a missing subject.
- [ ] Synthetic fixtures at two revisions, golden output for every fixture,
      input and error, and its place in the shared suites and its renderer's
      scenarios.
- [ ] A page under `docs/builtins/extractors/`, regenerated reference docs,
      READMEs, a runner coverage note and a changelog fragment.
- [ ] Passing checks: `tools check --fast`, the crates' tests, `docs:check` and
      CI.

## Related

- [Write your first extractor](first-extractor.md), and the
  [Rust](../reference/extractor-sdk.md) and
  [Go](../reference/go-extractor-sdk.md) extractor SDK references
- [Decomposable built-ins](../design/decomposable-built-ins.md) and the
  [extractor pass contract](../design/extractor-passes.md)
- [The extractor request contract](../contracts/extractors.md)
- [The built-ins](../builtins/README.md)
- [Contributing](../../CONTRIBUTING.md)
