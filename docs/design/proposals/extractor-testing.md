# Proposal: testing an extractor

Status: **decided**: the owner settled every question
([settled questions](#settled-questions)), and the
[feasibility check](#feasibility-check-preparation) confirmed the
`extractor.test.yaml` format, with runner changes it needs. Nothing here is
implemented. The commands it uses follow
[0121](https://github.com/githubnext/projections/blob/agorischek-cli-verification/.decisions/0121-check-validates-test-runs-tests.md)
(in [#2084](https://github.com/githubnext/projections/pull/2084)):
`projections check` validates and runs nothing, and `projections test` runs
every test file and everything that runs code. While this is reviewed, the
per-SDK work to make each extension harness pass the shared `well-formed` family
([#2027](https://github.com/githubnext/projections/issues/2027) to
[#2035](https://github.com/githubnext/projections/issues/2035), and
[#2041](https://github.com/githubnext/projections/issues/2041)) is paused.

A team that writes a custom extractor, or extends a built-in with stages of its
own, needs to know two things: that its own code does what it means, and that
the extractor does the right thing when Projections runs it. Today each of our
extractor SDKs answers with a testing package that does neither fully (ten did
when this was written; Ruby's and Swift's have since been removed). It runs the
extractor in the test's own process, against a fixture directory, with a request
the test builds by hand, checks the output with a copy of some of the Engine's
rules, and compares it with a golden file. That's an integration test that skips
the integration. It is slower and less precise than a unit test, and it promises
less than the Engine's own validation, which runs anyway the moment the
extractor is used.

This proposal gives a team two layers instead, each doing one job fully:

1. **Unit tests of the team's own code**, in its language's test runner, with no
   files, processes or CLI. The SDKs already make this possible: a stage is a
   function over a `Context` that a test can build in memory. The proposal makes
   it the documented first layer and fills two small gaps in the TypeScript and
   Python SDKs.
2. **Extractor tests through the CLI**: fixture repositories, expectations and
   snapshots in an `extractor.test.yaml` beside the definition, which
   `projections test extractors` runs, as `projections test` runs comparator and
   rule tests. Each case runs the extractor as Projections runs it, and the
   Engine validates and normalizes what it writes. The check that an extension
   keeps the built-in's items moves here too, implemented once, in Rust.

The in-process layer goes: its helpers are deprecated, with a removal issue for
each, once the CLI's replacements ship. Its copies of the Engine's checks stop
growing now; the `well-formed` family leaves the SDK conformance suite, and the
paused issues close.

## Contents

- [Recommendation in brief](#recommendation-in-brief)
- [Settled decisions this touches](#settled-decisions-this-touches)
- [Two different suites](#two-different-suites)
- [What ships today](#what-ships-today)
- [The problem](#the-problem)
- [The layers a team should have](#the-layers-a-team-should-have)
- [What each SDK provides for unit tests](#what-each-sdk-provides-for-unit-tests)
- [What the CLI provides for extractor tests](#what-the-cli-provides-for-extractor-tests)
- [Preservation, checked once by the runner](#preservation-checked-once-by-the-runner)
- [What happens to each helper](#what-happens-to-each-helper)
- [Migration and compatibility](#migration-and-compatibility)
- [Docs to change](#docs-to-change)
- [Order of work](#order-of-work)
- [Alternatives considered](#alternatives-considered)
- [Settled questions](#settled-questions)
- [Feasibility check: preparation](#feasibility-check-preparation)

## Recommendation in brief

| Question                                                                                           | Answer                                                                                                                                                                                                                                                                                    |
| -------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| How should a team test its extractor?                                                              | Unit-test its read and stage functions in memory, in its own language; test the extractor end to end with `extractor.test.yaml` cases that `projections test extractors` runs.                                                                                                            |
| What do the SDKs provide?                                                                          | What they have now for unit tests (`Context`, `Graph`, `Pipeline`, stage factories), plus, in TypeScript and Python, a failure that is an error and per-request state. No fake file systems, no request builders, no validation.                                                          |
| What does the CLI provide?                                                                         | `projections test extractors`: cases of fixture repositories with partial expectations and snapshots of the Engine's normalized extraction (or failure, or comparison), `--case` to run some, `--keep` to rerun a case under a debugger, and `preserves:` for extensions.                 |
| Where does preservation live?                                                                      | One Rust function in the Engine, run by the CLI on a case's two extractions, with a built-in's documented exceptions as data.                                                                                                                                                             |
| What happens to `fixtureRequest`, `isolated`, `matchGolden`, `compose` and the well-formed checks? | Frozen now; deprecated in every SDK once their replacements ship, each deprecation with a removal issue ([0048](../../../.decisions/0048-deprecation-optional-before-1-0.md)); then removed. Ruby's and Swift's, which hadn't shipped, are removed before 0.15.0, the owner decided.      |
| What happens to #2026 and the paused issues?                                                       | The family leaves the SDK conformance suite now, taking its gaps with it (258 of the suite's 351 now that Ruby's and Swift's harnesses are gone; 314 of 407 when this was written); its cases stay as a test of the Engine's reading. The ten issues close as not planned, pointing here. |

## Settled decisions this touches

- [0065](../../../.decisions/0065-end-to-end-tests-are-data-cases.md) A
  built-in's end-to-end tests are data cases, run by one runner through the CLI.
  This proposal gives teams what built-ins already have, and for the same
  reason: 0065 rejected "calling extractors in-process from the test" because
  "it skips the CLI's definition, trust, normalization and failure reporting,
  which are what users get". The customer-facing helpers are that rejected
  alternative. 0065's runner stays as it is until `extractor.test.yaml` can
  express its cases; then it moves onto `projections test extractors`, with a
  record that supersedes 0065 ([settled](#settled-questions)).
- [0111](../../../.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md)
  Each SDK depends on its language alone. This is about the SDK package's
  runtime dependencies, not about how a team tests. Nothing here adds a
  dependency to an SDK, and the SDKs don't call the CLI. A team's tests calling
  the `projections` CLI, which it has installed to run the extractor at all, is
  outside 0111.
- [0004](../../../.decisions/0004-one-engine.md) One Engine. The extension
  harnesses' well-formed checks are ten partial copies of the Engine's reading.
  Moving validation to the Engine, through the CLI, is the direction 0004 sets.
- [0016](../../../.decisions/0016-like-a-test-runner.md) Projections runs code,
  like a test runner. `projections test` runs comparator and rule tests
  ([0121](https://github.com/githubnext/projections/blob/agorischek-cli-verification/.decisions/0121-check-validates-test-runs-tests.md));
  extractor tests join them.
- [0017](../../../.decisions/0017-correctness-over-zero-setup.md) Correctness
  over zero setup. An extractor test that checks what the Engine accepts is
  worth more than one that runs without the CLI.
- [0019](../../../.decisions/0019-extractors-are-stage-pipelines.md) Extractors
  are stage pipelines, sharing a typed context that carries data, never
  settings. That's what makes a stage unit-testable in memory: build the
  context's analysis, run the stage, read the graph.
- [0021](../../../.decisions/0021-built-ins-from-public-parts.md) and
  [0009](../../../.decisions/0009-public-sdks-for-first-party.md) Built-ins are
  public parts and use the public SDKs. The built-ins gate's extension test (an
  in-language test that composes a convention through the library) stays; what
  it asserts about preservation moves to the runner, as for everyone.
- [0045](../../../.decisions/0045-extractions-combine-within-one-extractor.md)
  Extractions combine only within one extractor. A preservation case runs two
  extractors on the same fixture and compares their outputs; neither output
  feeds the other or appears in the other's extraction.
- [0100](../../../.decisions/0100-how-a-built-in-is-customized.md) A built-in is
  customized with data, a stage in its language, or a Starlark script. Scripts
  run inside the CLI and have no in-language harness at all, so runner-side
  tests are the only kind that reach them.
- [0048](../../../.decisions/0048-deprecation-optional-before-1-0.md)
  Deprecation is optional before 1.0, and each shipped deprecation has a removal
  issue. These helpers have shipped, so this proposal deprecates rather than
  breaks.
- [0011](../../../.decisions/0011-debt-only-steps-down.md) Recorded debt only
  steps down. Removing the `well-formed` family removes its gaps; nothing adds
  any.
- [0012](../../../.decisions/0012-additive-schemas.md) Additive schemas. The
  test file is a new schema, `extractor-tests/v0.json`; the `projections.test`
  document reports its cases.
- [0001](../../../.decisions/0001-extraction-on-owners-compute.md),
  [0002](../../../.decisions/0002-runs-last-in-ci.md),
  [0003](../../../.decisions/0003-ci-job-projects-own-commit.md),
  [0015](../../../.decisions/0015-synthetic-fixtures.md) and
  [0040](../../../.decisions/0040-no-surprise-network-use.md) Extractor tests
  run on the team's own machine or CI, in the job that built the commit, over
  the commit's own synthetic fixtures. They use the network only as a real run
  would, and with `--offline` a case that needs it is skipped, saying why.

## Two different suites

Two things are called "conformance" today, and only one is in question here.

- **The SDK conformance suite** is for us, the maintainers. It holds every SDK
  to one contract: the same request read the same way, the same messages, the
  same numbers. Its cases are in
  [`packages/schemas/fixtures/sdk/`](../../../packages/schemas/fixtures/sdk/),
  its runner is
  [`tools/scripts/sdk-conformance.mjs`](../../../tools/scripts/sdk-conformance.mjs),
  and each SDK has a driver
  ([the contract](../../contracts/extractors.md#conformance)). It stays. It
  loses the families that test the customer-facing harness: `well-formed` now
  (its cases stay, as a test of the Engine's own reading) and `preservation`
  when the harnesses are removed. The `composition` family, which tests
  `Pipeline`, stays.
- **The customer-facing test helpers** are what a team imports into its own
  tests: each SDK's `testing` package. They are what this proposal redesigns.

## What ships today

| SDK        | Package                                                                                                                                                                                                                                                                                                                                                                                                                 | Helpers                                                                                    | First released                                                                   |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- |
| TypeScript | `@githubnext/projections-sdk/extractor/testing` ([`testing.ts`](../../../packages/sdk/src/extractor/testing.ts), 169 lines)                                                                                                                                                                                                                                                                                             | `fixtureRequest`, `isolated`, `matchGolden`, `compose`, `UPDATE_GOLDEN`                    | `compose` v0.7.0, as `/decomposition/testing`; the rest v0.10.0 (#1351, #1357)   |
| Python     | `projections.testing` ([`testing.py`](../../../packages/cli/python/projections/testing.py), 291 lines)                                                                                                                                                                                                                                                                                                                  | `fixture_request`, `isolated`, `match_golden`, `compose`                                   | v0.12.0 (#1569)                                                                  |
| Go         | `extractor/pipeline` ([`preserve.go`](../../../packages/extractors/sdk-go/extractor/pipeline/preserve.go), 148 lines); `requestflows/flowstest` ([`flowstest.go`](../../../packages/extractors/sdk-go/requestflows/flowstest/flowstest.go))                                                                                                                                                                             | `pipeline.Preserve`; `flowstest.Compose`                                                   | `Preserve` v0.10.0; `flowstest` v0.6.0                                           |
| Rust       | `projections_extractor_sdk::testing` ([`testing.rs`](../../../packages/extractors/sdk/src/testing.rs), [`preservation.rs`](../../../packages/extractors/sdk/src/testing/preservation.rs)); not on crates.io, and its README tells teams to pin a release tag                                                                                                                                                            | `request`, `context`, `trusted`, `Process`, `extract`, `golden`, `compose`, `compose_with` | fixtures and goldens v0.1.0; `compose` v0.10.0, each as a Git tag                |
| .NET       | `GitHubNext.Projections.Extractor.Testing` ([`Preservation.cs`](../../../packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor.Testing/Preservation.cs), 239 lines)                                                                                                                                                                                                                                           | `Preservation.Compose`, `ComposeAsync`                                                     | built in v0.10.0 (#1292); its package attached to releases since v0.13.0 (#1800) |
| Java       | `projections-extractor-testing` ([`Preservation.java`](../../../packages/extractors/sdk-java/extractor-testing/src/main/java/com/githubnext/projections/extractor/testing/Preservation.java), 200 lines)                                                                                                                                                                                                                | `Preservation.compose`                                                                     | v0.13.0 (#1795, #1799)                                                           |
| PHP        | `GitHubNext\Projections\Extractor\Testing` ([`src/Testing/`](../../../packages/extractors/sdk-php/src/Testing/), 457 lines)                                                                                                                                                                                                                                                                                             | `Fixtures::request`, `Golden::match`, `Preservation::compose`; `WellFormed` is internal    | v0.13.0 (#1887)                                                                  |
| Elixir     | `Projections.Testing` ([`testing.ex`](../../../packages/extractors/sdk-elixir/lib/projections/testing.ex) and [`testing/`](../../../packages/extractors/sdk-elixir/lib/projections/testing/), 455 lines)                                                                                                                                                                                                                | `fixture_request/2`, `match_golden/2`, `Preservation.compose/3`                            | v0.14.0 (#1891)                                                                  |
| Ruby       | `GitHubNext::Projections::Testing` ([`testing.rb`](https://github.com/githubnext/projections/blob/1e0d7da8935cf1ce7f5dec195e98aeb411e53b6d/packages/extractors/sdk-ruby/lib/githubnext/projections/testing.rb) and [`testing/checks.rb`](https://github.com/githubnext/projections/blob/1e0d7da8935cf1ce7f5dec195e98aeb411e53b6d/packages/extractors/sdk-ruby/lib/githubnext/projections/testing/checks.rb), 329 lines) | `fixture_request`, `match_golden`, `compose`                                               | Never released: removed before 0.15.0 (owner's decision)                         |
| Swift      | `ProjectionsExtractorTesting` ([`Sources/ProjectionsExtractorTesting/`](https://github.com/githubnext/projections/blob/1e0d7da8935cf1ce7f5dec195e98aeb411e53b6d/packages/extractors/sdk-swift/Sources/ProjectionsExtractorTesting/), 459 lines in seven files)                                                                                                                                                          | `Preservation.compose`                                                                     | Never released: removed before 0.15.0 (owner's decision)                         |

About 3,000 lines across ten SDKs when this was written, most of it the same
harness written ten times; Ruby's and Swift's have since been removed. The
[extractor contract's concept table](../../contracts/extractors.md#sdk-consistency)
lists `compose` as a concept every SDK has ("Check an extension preserves the
built-in's items"). None of the `projections init` starters uses these helpers.

## The problem

### What the in-process layer runs isn't what Projections runs

- **The request is made up.** `fixtureRequest` builds a request with a
  placeholder definition (`extractor.command: ['node']`, `renderer: 'graph'`),
  in `materialized` mode, with no runner-provided file list, no declared scope
  and no project
  ([`testing.ts:35-46`](../../../packages/sdk/src/extractor/testing.ts)); the
  SDK walks the directory instead. The runner's request has all of them. An
  extractor that reads outside its declared scope, or misreads
  `repository.project` in a nested project, passes. Python's `fixture_request`,
  PHP's `Fixtures::request` and Ruby's `fixture_request` build the same kind of
  request
  ([`testing.py:40-55`](../../../packages/cli/python/projections/testing.py),
  [`Fixtures.php:27-44`](../../../packages/extractors/sdk-php/src/Testing/Fixtures.php));
  Elixir's also takes definition overrides.
- **The process is simulated.** `isolated` exists because the TypeScript and
  Python SDKs record subject anchors in module state
  ([`_subject.py`](../../../packages/cli/python/projections/_subject.py)), as
  they do warnings
  ([`_report.py:62-68`](../../../packages/cli/python/projections/_report.py)),
  and `fail()` exits the process
  ([`report.ts:101-119`](../../../packages/sdk/src/extractor/report.ts)). So a
  test can't exercise a failure the way a process reports it, and has to reset
  state between extractions that a real process never shares.
- **Validation is partial, and in ten dialects.** Each `compose` checks the
  extraction's structure with its own code: a JSON Schema in TypeScript
  ([`testing.ts:99-140`](../../../packages/sdk/src/extractor/testing.ts)),
  hand-written checks elsewhere (Swift's `WellFormed*.swift`, PHP's
  `WellFormed.php`, Ruby's `checks.rb`, Elixir's `extraction.ex` and
  `extraction_item.ex`, Python's `_check_extraction`). Each says in a comment
  that domain schemas and vocabularies are the Engine's to check
  ([`testing.py:189-191`](../../../packages/cli/python/projections/testing.py),
  [`WellFormed.swift:3-5`](https://github.com/githubnext/projections/blob/1e0d7da8935cf1ce7f5dec195e98aeb411e53b6d/packages/extractors/sdk-swift/Sources/ProjectionsExtractorTesting/WellFormed.swift)).
  The Engine checks them
  ([`validate_domain`](../../../packages/engine/src/validate/domain.rs), called
  from
  [`parse/extraction.rs`](../../../packages/engine/src/parse/extraction.rs)),
  along with declarations, bases and size limits. A `database/v0` extraction the
  Engine rejects can pass every harness.
- **The golden is the wrong document.** `matchGolden` compares what the SDK
  produced, before the Engine reads and normalizes it. What a user sees, and
  what a comparison matches, is the normalized extraction
  `projections show --json` prints.

### Making the copies agree costs more than it returns

[#2026](https://github.com/githubnext/projections/pull/2026) generated a
`well-formed` family of 50 cases from the Engine's own reading
([`well-formed.json`](../../../packages/schemas/fixtures/sdk/well-formed.json))
and asked every harness to report the Engine's first problem in the shared
words. When this proposal was written, 314 of the 407 gaps
[`gaps.json`](../../../packages/schemas/fixtures/sdk/gaps.json) declared were
cases of that family that a harness didn't pass. With Ruby's and Swift's
harnesses removed since, 258 of 351 remain, across the eight harnesses left:

| SDK                   | `well-formed` gaps                             |
| --------------------- | ---------------------------------------------- |
| Rust                  | 39                                             |
| Go                    | 37                                             |
| .NET                  | 37                                             |
| TypeScript            | 34                                             |
| Java                  | 34                                             |
| Elixir                | 28                                             |
| Python                | 27                                             |
| PHP                   | 22                                             |
| Ruby, Swift (removed) | 29 and 27, before their harnesses were removed |

Most are not missed defects. The harness rejects the extraction, but with other
words, or names another problem first (the reasons in `gaps.json`: "The harness
says its own words", "The harness reports another problem first"). Even Rust,
which depends on the Engine, gaps 39. Closing them means teaching eight
languages the Engine's order of checks and its messages, and teaching them again
whenever the Engine changes. A team gains nothing from it: the Engine reads the
extraction with its own words the first time the extractor runs.

### The CLI already does more

`projections check` already runs a custom extractor as Projections runs it and
checks what the in-process layer can't
([`check/projection.rs`](../../../packages/cli/src/check/projection.rs),
[commands](../../runner/commands.md)). By default, unless it's narrowed to
renderer scenarios:

- the definition is valid;
- the working tree extracts, and the Engine validates and normalizes the result;
- a rerun gives the same extraction, up to declared `volatile` fields
  (`--strict-determinism` fails on a difference instead of warning; `observed`
  extractions aren't rerun);
- audits warn when the declared scope doesn't hold, when the extractor reads
  files beside itself, and when `data` holds fields that churn as unrelated
  items change;
- the extraction compares with `HEAD`;
- comparator tests (`comparator.test.yaml`, with `--update` and `--coverage`)
  and structural rule tests (`rules.test.yaml`) pass (under 0121 these move to
  `projections test`);
- the renderer draws it (`--no-render` skips the browser checks).

`--from FILE` checks a saved or hand-made extraction, and `projections validate`
validates one. Under
[0121](https://github.com/githubnext/projections/blob/agorischek-cli-verification/.decisions/0121-check-validates-test-runs-tests.md)
all of this except the definition and the supplied extraction moves to
`projections test`. What the CLI lacks for extractor tests is in
[what the CLI provides](#what-the-cli-provides-for-extractor-tests).

### Built-ins already moved

Built-ins' end-to-end tests became data cases run through the CLI
([0065](../../../.decisions/0065-end-to-end-tests-are-data-cases.md),
[`tools/scripts/extractor-cases.mjs`](../../../tools/scripts/extractor-cases.mjs)).
A team can't use that runner: it lives in this repository's `tools/`, and it
runs built-ins by ID. Customers got the in-process helpers instead.

## The layers a team should have

| Layer               | What it tests                                                                                                   | Runs                                                                                                                                 | Catches                                                                                                                                                                                                                                |
| ------------------- | --------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. Unit tests       | The team's own functions: parsing a file's text into a model, each stage over a model, a pipeline's composition | The language's own test runner, in memory                                                                                            | Logic: a task left out, a relationship drawn to the wrong ID, a stage placed before the one it needs                                                                                                                                   |
| 2. Extractor tests  | The extractor as a program, on small fixture repositories                                                       | `projections test extractors --trust`                                                                                                | Wiring: the request, the inputs as the definition gives them, reads through `repository.root`, the declared scope, failure reports, the Engine's validation, what a comparison shows, and that an extension keeps the built-in's items |
| 3. The working tree | The projection on the real repository                                                                           | `projections test --trust`: the extraction, its audits and the comparison with `HEAD` (`extractors`), and the renderer (`renderers`) | The definition, determinism, churn, the renderer                                                                                                                                                                                       |

Layer 1 is where most tests go: they're fast, precise, and need nothing but the
SDK. Layer 2 has a few cases per extractor, each a small made-up repository.
Layer 3 runs in CI as it does now.

### Layer 1: unit tests, in TypeScript

The [TypeScript guide's](../../guides/write-an-extractor.md) Turborepo extractor
reads `turbo.json` in `readTurbo(request, options)`. Split it, so the parsing is
a pure function of the file's text and `readTurbo` only reads:

```ts
// src/turbo.ts
import {fail, type Request} from '@githubnext/projections-sdk/extractor'

/** The model of one turbo.json, from its text; throws on text that isn't JSON with comments. */
export function parseTurbo(text: string, file: string): Turbo {
  /* … the parsing readTurbo does today … */
}

/** Reads the revision's turbo.json, or undefined when the revision has none; fails, saying why, when it isn't JSON. */
export function readTurbo(request: Request, options: Options): Turbo | undefined {
  if (!request.subjectExists(options.file)) return undefined
  const text = request.readText(options.file)
  try {
    return parseTurbo(text, options.file)
  } catch {
    // An uncaught error is summarized in the SDK's words (decision 0034); fail() shares these.
    fail(`${options.file} isn't valid JSON`)
  }
}
```

Then the tests need no files:

```ts
// test/turbo.test.ts
import assert from 'node:assert/strict'
import test from 'node:test'
import {Context} from '@githubnext/projections-sdk/extractor'
import {defaults, parseTurbo, RESERVED, TURBO} from '../src/turbo.ts'
// The team's stage, from the guide's step 7, in a module of its own so a test can import it.
import {owners} from '../../../.github/projections/turbo-tasks/owners.ts'

const options = {file: 'turbo.json', ignore: ['dev']}
const context = (text: string) => new Context(parseTurbo(text, 'turbo.json'), RESERVED)

test('comments and trailing commas are allowed', () => {
  const turbo = parseTurbo('{"tasks": {"lint": {},}} // shared', 'turbo.json')
  assert.deepEqual(turbo.tasks.map(task => task.name), ['lint'])
})

test('^build draws an upstream dependency, and ignored tasks are left out', async () => {
  const run = context('{"tasks": {"build": {"dependsOn": ["^build"]}, "dev": {"persistent": true}}}')
  await defaults(options).run(run)
  assert.deepEqual(run.graph.entities().map(entity => entity.id), ['task:build'])
  assert.deepEqual(run.graph.relationships().map(relationship => relationship.id), ['depends-on:task:build->^task:build'])
})

test("the owners stage connects a team to each task it owns, and to no task the revision lacks", async () => {
  const run = context('{"tasks": {"web#deploy": {}}}')
  await defaults(options).after(TURBO.TASKS, owners({'web#deploy': 'web', 'api#deploy': 'api'})).run(run)
  assert.deepEqual(run.graph.relationships().map(relationship => relationship.id), ['owns:team:web->task:web#deploy'])
})
```

### Layer 1: unit tests, in Python

The same shape in Python, for an extractor that reads a `services.toml` catalog
(Python 3.11's `tomllib`):

```python
# extractor/catalog.py (excerpt)
import tomllib
from projections import Context, Pipeline, Stage, stage_names

CATALOG = stage_names("catalog", SERVICES="services", CALLS="calls")
RESERVED = ["service"]

def parse_catalog(text: str) -> dict:
    return tomllib.loads(text)

def services() -> Stage:
    def run(context: Context) -> None:
        for name, service in sorted(context.analysis.get("services", {}).items()):
            context.graph.entity({"id": f"service:{name}", "kind": "service", "label": name,
                                  "data": {"tier": service.get("tier", "standard")}})
    return Stage(CATALOG.SERVICES, run)

def calls() -> Stage:
    def run(context: Context) -> None:
        drawn = {entity["id"] for entity in context.graph.entities()}
        for name, service in sorted(context.analysis.get("services", {}).items()):
            for callee in service.get("calls", []):
                if f"service:{callee}" in drawn:
                    context.graph.connect({"kind": "calls", "from": f"service:{name}", "to": f"service:{callee}"})
    return Stage(CATALOG.CALLS, run)

def defaults() -> Pipeline:
    return Pipeline([services(), calls()])
```

```python
# tests/test_catalog.py
from projections import Context
from extractor.catalog import RESERVED, defaults, parse_catalog

def run(text: str) -> Context:
    context = Context(parse_catalog(text), RESERVED)
    defaults().run(context)
    return context

def test_a_service_without_a_tier_is_standard():
    assert run('[services.api]\n').graph.entities()[0]["data"] == {"tier": "standard"}

def test_a_call_to_a_service_the_catalog_lacks_draws_nothing():
    context = run('[services.api]\ncalls = ["billing"]\n')
    assert context.graph.relationships() == []
```

These run with `pytest` and nothing else: no fixture directory, no request, no
`isolated`.

A team that wants to assert, in a unit test, that its stage leaves the
built-in's items alone compares two graphs, with no harness: run `defaults()`
and the composed pipeline over two contexts built from the same analysis, and
assert that every item of the first is in the second, unchanged. Extractor tests
make the same check on real runs, with
[`preserves`](#preservation-checked-once-by-the-runner).

### Layer 2: extractor tests, through the CLI

The test file sits beside the definition, as `comparator.test.yaml` and
`rules.test.yaml` do, and names fixture repositories relative to itself:

```text
.github/projections/turbo-tasks/
  projection.json
  extract.mts              the team's extension: the extractor's defaults and its owners stage
  extractor.test.yaml
  tests/
    shop/turbo.json        a small made-up project
    shop-with-lint/turbo.json
    broken/turbo.json      a turbo.json that isn't JSON
    empty/.gitkeep
    shop.extraction.json   a snapshot, written by --update
```

```yaml
# .github/projections/turbo-tasks/extractor.test.yaml
format: projections.extractor-tests
version: 0
cases:
  - name: shop
    repository: tests/shop
    inputs: {owners: {web#deploy: web}}
    snapshot: tests/shop.extraction.json
    expect:
      entities: [{id: task:web#deploy, data: {cache: false}}]
      relationships: [{id: owns:team:web->task:web#deploy}]

  - name: a revision without turbo.json is absent
    repository: tests/empty
    expect: {presence: absent, missingInputs: [turbo.json]}

  - name: a turbo.json that isn't JSON fails, saying so
    repository: tests/broken
    # The summary the extractor gives fail(); an error it doesn't catch is
    # summarized in the SDK's own words (decision 0034).
    expect: {failure: turbo.json isn't valid JSON}

  - name: adding a task shows as one added task
    before: tests/shop
    after: tests/shop-with-lint
    expect:
      changes: [{item: task:lint, status: added}]
      count: {changes: 1}

  - name: the owners stage keeps every task the extractor finds
    repository: tests/shop
    inputs: {owners: {web#deploy: web}}
    preserves:
      extractor: {command: [node, tools/turbo-extractor/src/main.ts], sources: [tools/turbo-extractor/src]}
      added: [owns:team:web->task:web#deploy, team:web]
```

```sh
projections test extractors -p turbo-tasks --trust            # the extractor tests (and the working tree's extraction and audits)
projections test extractors -p turbo-tasks --trust --update   # write or rewrite the snapshots, then review them
projections test extractors -p turbo-tasks --trust --keep     # keep each case's copy and request, to rerun one by hand
projections test --trust                                      # every test: comparators, rules, extractors, renderers
```

A team adds `projections check`, then `projections test --trust`, to its test
script beside `npm test` or `pytest`.

## What each SDK provides for unit tests

**Already in every SDK.** A stage is a value with a name and a function over a
`Context`, and a `Context` is built from an analysis and the reserved
namespaces: `new Context(analysis, reserved)` in TypeScript
([`pipeline.ts:178`](../../../packages/sdk/src/extractor/pipeline.ts)),
`Context(analysis, reserved)` in Python
([`_pipeline.py:178`](../../../packages/cli/python/projections/_pipeline.py)),
and the same concept in each SDK
([the concept table's "Compose a pipeline of stages"](../../contracts/extractors.md#sdk-consistency)).
`Graph` keeps the items, `Pipeline.run` runs a composition, and `before`,
`after`, `replace` and `without` compose one. That is everything a unit test of
a stage, a pipeline or a team's extension needs. The gap is in the docs, which
only show whole-extraction tests.

**Two additions, in TypeScript and Python only**, where the other eight SDKs
already have them:

1. **A failure that is an error.** In TypeScript and Python, `fail()` writes the
   failure report and exits the process
   ([`report.ts:101-119`](../../../packages/sdk/src/extractor/report.ts),
   [`_report.py:78`](../../../packages/cli/python/projections/_report.py)), so a
   unit test can't call code that fails for a reason of its own. The other SDKs
   have an error a function throws and the entry point reports (`Failed`,
   `ExtractorFailedException`, `ExtractorFailure`, `ExtractorFailedError`: the
   concept table's "The failure, as an error"). TypeScript and Python get one,
   named in their idiom; `fail()` stays, and is that error thrown and reported
   at the top.
2. **Subject anchors and warnings on the request.** Go keeps them on the
   request, not in package state (as
   [the contract](../../contracts/extractors.md#sdk-consistency) notes for
   `Request.Finish`). TypeScript and Python move them onto the request too, so
   two extractions in one process never share them. That ends the need for
   `isolated`.

**Not provided, on purpose.** No SDK gets a fake file system, an in-memory
request or a request builder. Reading goes through the SDK's safe paths (within
the scope, never through a symbolic link, from Git objects when given them), and
a fake would be one more copy of that behavior in ten languages: the same trap
as the well-formed checks. The read step stays thin (it reads text through the
request), and the parsing it calls is a pure function the unit tests call
directly. The read step itself is covered by extractor tests, which use the real
one.

Each SDK's README gets a short "Test it" section showing a stage's unit test in
its language and test runner, and pointing at the CLI for the rest.

## What the CLI provides for extractor tests

### What the CLI lacks today

1. **A revision that is a directory.** Today's `check` examines the working tree
   and `HEAD` of the repository it runs in. `--from` takes an extraction, not a
   repository; `-C` and `--root` choose a project, not the revision to examine
   ([CLI reference](../../reference/cli.md#global-options)). There's no way to
   say "run this projection's extractor on that fixture directory".
2. **Several inputs in one run.** One projection has one working tree.
3. **Expectations about an extraction.** Comparator tests have `expect` and
   snapshots; extractions have neither.
4. **Preservation.** Nothing in the CLI compares an extension's extraction with
   its built-in's.
5. **A fast loop.** By default today's `check` extracts the working tree and
   compares it with `HEAD`, and draws it, even when a team only wants its tests.
   Under 0121, `test extractors` with `--case` is that loop.
6. **A way to debug a case.** The built-ins' runner has `--keep`; the CLI has
   nothing like it.

### The additions

**Extractor tests in `projections test extractors`.** For each projection with
an `extractor.test.yaml` beside its definition, `test extractors` (and plain
`test`) runs its cases, beside the working tree's extraction and its audits,
even when the working tree fails to extract (cases use their own fixtures). The
step passes with "N cases pass", and fails listing each failing case with what
it expected and what it got. A projection that has a custom extractor and no
test file gets a note, `No extractor tests beside projection.json`, not a
warning: unlike a comparator, most custom extractors start without tests.
`projections check` never runs them: it validates `extractor.test.yaml` against
its schema and runs nothing.

**No vacuous passes.** A case that would run repository code needs `--trust`.
Without it, `test` lists the case as skipped, with why, as it does every run it
skips (0121); a case skipped for trust stays a skip, never a pass. A `--case`
that names no case fails, saying which. `test extractors` fails for running
nothing only when it has neither a case to run nor a working-tree extraction to
check; a custom extractor with no test file still gets its extraction and
audits, and the note above. An expected `failure` matches only the extractor's
own failure report: a launch error, a timeout, or output the Engine rejects
always fails the case, naming which it was.

**The file**, `extractor.test.yaml`, validated against a new
`extractor-tests/v0.json`, in the same restricted YAML and with the same rules
for paths (relative to the file, `/`-separated, inside the repository) as
[comparator tests](../../contracts/comparisons.md#comparator-tests). Each case
has:

| Field                                 | Meaning                                                                                                                                                                                                                                                                                                                                                                             |
| ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `name`                                | Unique within the file.                                                                                                                                                                                                                                                                                                                                                             |
| `repository`, or `before` and `after` | What the case examines: a directory, relative to the file. Two give a comparison case. By default the directory is the definition's project; with `project`, it's a whole repository.                                                                                                                                                                                               |
| `project`                             | Optional: the project inside a whole-repository fixture, as a path relative to its root (`packages/app`), for a nested project that reads a root lockfile or a sibling package.                                                                                                                                                                                                     |
| `inputs`                              | Merged over the definition's `inputs` for this case.                                                                                                                                                                                                                                                                                                                                |
| `expect`                              | Partial expectations: `presence`, `missingInputs`, `entities` and `relationships` (each item selected by `id`, its listed fields matched), `count`, `metadata`, `warnings`, `failure` (text the extractor's failure summary contains; such a case expects nothing else). A comparison case uses the comparator tests' expectation language (`changes`, `steps`, `groups`, `count`). |
| `snapshot`                            | A file holding the whole outcome: the Engine's normalized extraction, as `projections show --json` gives it at `.extraction`, or the failure report, or the comparison.                                                                                                                                                                                                             |
| `preserves`                           | An extension's baseline: see [preservation](#preservation-checked-once-by-the-runner).                                                                                                                                                                                                                                                                                              |

A case has `expect`, `snapshot` or `preserves`, or the file is invalid, and an
empty `expect` that is a case's only assertion is rejected too, as comparator
tests reject a case that asserts nothing. Snapshots are written as comparator
snapshots are (keys sorted, two-space indented, a final newline), compared by
value, and written or rewritten only by `--update`, which never changes an
expectation. Paths that differ from machine to machine are written as
placeholders, `<repository>` for the case's copy, as the built-ins' runner does.

### How a case runs

The protocol already keeps two revisions apart: the definition's, where the
extractor's code and working directory come from, and the examined one, at
`repository.root`
([exact source](../../runner/execution.md#exact-source-and-explicit-execution)).
A case's directory is the examined revision's project:

- **Where it goes.** By default the CLI writes the directory into a fresh
  temporary repository at the definition's project path, so `repository.project`
  is what it is in a real run. A nested project that reads files outside itself
  (a root lockfile, a sibling workspace package such as `packages/shared`, as
  the [scope rules](../../runner/execution.md) allow) names a whole-repository
  fixture and its `project` instead: the CLI writes the fixture as the
  repository's root and examines that project in it, so those inputs are where a
  real run finds them.
- **How it runs.** Exactly as the runner places this definition's extractor on a
  commit that isn't checked out, in a temporary copy
  ([placement](../../runner/execution.md#exact-source-and-explicit-execution)):
  from the working tree's definition and sources; with
  `extractor.access: files`, with nothing prepared and no `repository.checkout`,
  linking the installed packages only for the extractor's own imports; otherwise
  borrowing the checkout's installed dependencies. The request is the one the
  runner builds for that copy (its file list, the declared scope, the project, a
  result file).
- **Containers.** With `--container-image`, a case runs in the container only
  where a run would today: for a repository-owned executable extractor, on a
  read-only copy, with nothing prepared. The runner refuses container mode for
  installed built-ins and their Starlark scripts
  ([`extract.rs`](../../../packages/cli/src/runtime/extract.rs),
  [`scripted.rs`](../../../packages/cli/src/runtime/scripted.rs)), so a
  built-in's case, a `preserves` case whose baseline is a built-in, and a case
  that needs preparation fail in container mode, saying why, rather than run
  outside it. Preparing inside a container is out of scope for the first
  version, and outside the feasibility check.
- **Preparation.** A case runs the
  [environment's prepare steps](../../runner/environments.md) its definition
  selects, as a real run does
  ([`environment/mod.rs`](../../../packages/cli/src/environment/mod.rs)): all of
  them when `execution.prepare` is omitted, only those it names when it names
  some, and none for an empty list. It runs them in its copy, under `--trust`,
  exactly as a real run of another commit does, and gives the extractor the
  build outputs it declares. An extractor that reads only files
  (`access: files`) runs none, as in a real run. Without `--trust`, a case that
  needs preparation is listed as skipped, with why. Extractors differ from
  comparators here: a comparator reads two extractions and needs nothing set up,
  while an extractor often needs its project installed, restored or built first,
  so preparation is part of a case from the first version, as the
  [feasibility check](#feasibility-check-preparation) confirmed. A case decides
  whether it's skipped (offline, or without trust) from the definition before it
  runs any step. A case whose extractor reads Node packages always installs its
  fixture's own, unless a declared step does, so it never borrows the
  developer's checkout. An extractor that builds itself (a Swift package, which
  `swift run` builds in the projection's extractor cache) may reuse that cache
  from case to case, but each case still launches it.
- **Offline.** Cases follow the run: with `--offline` (or the configuration's
  equivalent), a case whose extractor or prepare steps need the network is
  listed as skipped, with why, before anything runs; without it, cases may use
  the network as a real run does. Outside a container `--offline` is
  [best effort](../../runner/network.md): a tool that ignores the ecosystems'
  offline variables still reaches the network.
- **Validated by the Engine.** The Engine reads and normalizes what the
  extractor writes, so every case is validated as a user's extraction is:
  schema, domain rules, declarations, limits. A comparison case extracts both
  sides this way and compares them with the projection's comparator, as
  `projections compare` does.
- **Outcomes, not audits.** A case checks what the extractor writes. Whether it
  stays in its declared scope and reads nothing beside itself stays the
  working-tree audits' job, as today.

Before the step ships, it should be proved on a nested Node project, a
files-only extractor, a Swift package and a Java program run by the source
launcher, which cover the placements and the SDKs the CLI hands an extractor,
and on the four built-ins of the
[feasibility check](#feasibility-check-preparation), which cover preparation.

### Where fixtures live

Fixtures are files of the team's repository, which raises two risks:

- **The definition's digest.** It hashes every file under the definition's
  declared sources
  ([`definitions.rs`](../../../packages/cli/src/runtime/definitions.rs)), and
  the documented layout declares a projection's whole folder as a source
  ([definitions](../../contracts/definitions.md)). So fixtures and snapshots
  have one reserved place, the `tests/` directory beside the test file, and
  every fixture and snapshot path a case names must be inside it. A preservation
  baseline's program (`preserves.extractor`'s command and sources) follows the
  definition's own path rules instead, since it's code and its sources count in
  its digest. The CLI leaves `tests/` and the test file out of the digest and
  out of the copy of the definition's own files, even inside a declared source,
  as comparator tests promise of their files
  ([comparator tests](../../contracts/comparisons.md#comparator-tests)). A test
  file is invalid if `tests/` holds the extractor's command or any of its
  declared sources other than the projection's folder itself, so a test file can
  never take the extractor's real code out of the digest. A regression test
  edits a fixture and a snapshot and checks that the working tree's extraction
  and its definition digest don't change.
- **The working tree's extraction.** It sees the fixtures like any other file,
  so an extractor that finds its inputs across the whole repository (every
  `*.csproj`, every `turbo.json`) would draw the fixtures too. A team leaves
  `tests/` out of the extractor's discovery (its `execution.scope`, or the
  extractor's own ignore option), and the guide says so. `test extractors` warns
  when the working tree's extraction has evidence in `tests/`; an extractor that
  writes no evidence escapes that warning, so the guide's rule is what covers
  it.

### Running, debugging and reporting

**Selecting what runs.** `projections test extractors` runs extractor tests with
the working tree's extraction; `projections test comparators rules` stays the
millisecond loop. **`--case NAME`** (repeatable) runs only the cases named.

**`--keep`** keeps each case's temporary copy, the request the extractor was
given and every file that request names (its file list, its generation store),
and prints a command that reruns the extractor as the runner ran it: the program
and arguments the runner launched (with the SDK it supplies on the class path or
`PYTHONPATH`, say), the working directory, and the names of the environment
variables it set, never their values when they're the user's own. A developer
adds a debugger flag and reruns it. That replaces what running `extract` in a
test process was for. In its first version the command is printed only for a
case that ran on the host: a case run in a container keeps its files, but its
request names the container's paths.

**Output.** The cases are part of the `projections.test` document (`--json`),
and the exit status is nonzero when a case fails, so a test script or CI job
needs nothing else.

### Implementation sketch

- A module beside
  [`comparator_tests/`](../../../packages/cli/src/comparator_tests/) (its
  `paths`, `sources`, `run` and `step` split fits), run by
  `projections test extractors`.
- A revision source for "this directory, at this project path", beside the
  working tree and commits, placed by the runner's existing placement
  ([`placement.rs`](../../../packages/cli/src/runtime/placement.rs)).
- The schema in `packages/schemas/schemas/extractor-tests/v0.json`, and the
  expectation matcher shared with comparator tests, which already match partial
  objects and report a JSON pointer, line and column for each mismatch.
- An agent tool beside `run_comparator_tests`, so `projections mcp` can run
  them, can follow.

## Preservation, checked once by the runner

An extension that adds stages to a built-in should keep every item the built-in
finds, unchanged, and may add items of its own
([the stage contract](../extractor-stages.md#conformance)). Today eight
harnesses check that in-process. Instead, a case says what its extension
preserves:

```yaml
preserves:
  # The baseline: a built-in, as a definition names one (openapi-spec@2 pins it),
  # or a program of the team's own, as a definition's extractor takes one:
  #   extractor: {command: [go, run, ./cmd/flows-defaults], sources: [cmd/flows-defaults]}
  extractor: openapi-spec
  inputs: {}                     # the baseline's inputs; default: the case's
  exceptionsOf: go-request-flows # a built-in's documented exceptions, for a program that composes its library
  except:                        # changes the case allows, each with why
    - {collection: entities, ids: "func:*", fields: [kind, data.folds], reason: a new entry point changes the role a function runs in}
  added: [owns:team:web->task:web#deploy, team:web]   # optional: exactly the items the extension adds
```

The CLI extracts the case's project twice with the baseline and twice with the
projection's extractor, each run in a fresh copy of the same fixture, with the
same generation store, and fails, naming the item and each changed field with
its old and new value, unless:

- the baseline is present and has at least one item: a baseline with nothing in
  it proves nothing, so it fails the case rather than passing it;
- both extractions have the same schema;
- each side's two runs give the same extraction, judged as `check`'s rerun
  judges one (the Engine's `vary`, with that side's `volatile` declarations);
- every item of the baseline is in the extension's extraction, in the same
  collection, unchanged after the Engine normalizes both, apart from the fields
  an exception names. A `volatile` declaration excuses nothing here: it's
  written by the extraction, so an extension could otherwise waive its own
  changes. No exception waives a missing item;
- when the case lists `added`, the items the extension adds are exactly those.

The step reports each extraction's extractor and version (from its provenance),
how many items each exception excused, and warns about an exception that excused
none.

The comparison is one Rust function in the Engine, lifted from the Rust SDK's
[`preservation.rs`](../../../packages/extractors/sdk/src/testing/preservation.rs),
which then calls it. A built-in's documented exceptions become data in its
descriptor (`projections extractor view --json`): a case whose baseline is that
built-in inherits them, and a program baseline that composes its library names
them with `exceptionsOf`. `go-request-flows`' exception for function entities,
whose `kind` and `data.folds` may change
([`flowstest.go`](../../../packages/extractors/sdk-go/requestflows/flowstest/flowstest.go)),
is the only one today. A case's own `except` entries need a `reason`.

**Which baseline.** A team that composes a built-in's library in its own
language (a Go program calling `requestflows.Default`, a Node module calling a
library's `defaults`) names a program of its own that runs the library's
defaults alone. It's a few lines (`await run()` in the TypeScript guide's
`tools/turbo-extractor/src/main.ts`), and it uses the library version the team's
lockfile pins, the same one the extension composes. Naming the CLI's bundled
built-in instead could compare two versions of the library. A team that
customizes a format built-in with a Starlark script names nothing:
`preserves: {}` on such a definition means the same built-in, at the version the
definition runs, with its inputs and without the script, since the script runs
inside the CLI on that version.

`Replace` and `Without` change built-in items on purpose, so a case that uses
them doesn't name `preserves`; its expectations say what it changed.

## What happens to each helper

| Helper                                                                                                                 | Where                                                        | What replaces it                                                                                          | Fate                                                                                                                                                                                                                                   |
| ---------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `fixtureRequest` / `fixture_request` / `Fixtures::request`                                                             | TypeScript, Python, PHP, Ruby, Elixir                        | Unit tests of a pure parse function; extractor tests for the read step; `--keep` to debug                 | Deprecated when extractor tests ship, then removed; reading splits into a pure parse plus a thin read (owner's decision)                                                                                                               |
| `isolated`                                                                                                             | TypeScript, Python                                           | Per-request subject anchors                                                                               | Deprecated once that state is per request, then removed                                                                                                                                                                                |
| `matchGolden` / `match_golden` / `Golden::match`, `UPDATE_GOLDEN`                                                      | TypeScript, Python, PHP, Ruby, Elixir                        | `snapshot` in `extractor.test.yaml` with `--update`; for other values, the test framework's own snapshots | Deprecated when extractor tests ship, then removed                                                                                                                                                                                     |
| `compose` / `Preserve` / `Preservation.compose` / `ComposeAsync`                                                       | TypeScript, Python, Go, .NET, Java, PHP, Elixir, Ruby, Swift | `preserves` in an extractor test; in a unit test, two graphs compared                                     | Frozen now; deprecated when `preserves` ships and the built-ins have moved; then removed                                                                                                                                               |
| `flowstest.Compose`                                                                                                    | Go `requestflows`                                            | `preserves` with `exceptionsOf: go-request-flows`                                                         | As `compose`                                                                                                                                                                                                                           |
| Well-formed checks (`WellFormed`, `checks.rb`, `extraction.ex`, `_check_extraction`, the schema check in `testing.ts`) | Internal to each harness                                     | The Engine, through the CLI                                                                               | Frozen now; removed with `compose`                                                                                                                                                                                                     |
| `testing::compose`, `compose_with`                                                                                     | Rust                                                         | `preserves`                                                                                               | Calls the Engine's preservation function once it exists; then as `compose`                                                                                                                                                             |
| `request`, `context`, `trusted`, `Process`, `extract`, `golden`                                                        | Rust                                                         | Extractor test cases                                                                                      | Removed, with no deprecation period, once the Rust built-ins' tests that use them (such as [`terraform-configuration`'s](../../../packages/extractors/terraform-configuration/tests/extend.rs)) have moved to cases (owner's decision) |

**The `well-formed` family and the paused issues.** Stop all work on them now.
Take the family out of the SDK conformance suite at once, with its 258 gaps
(0011 allows that: a gap for a case that no longer exists must go). Keep its
cases and their generator
([`tests/well_formed.rs`](../../../packages/extractors/sdk/tests/well_formed.rs))
as a test of the Engine's own reading, which is what they were generated from.
Close [#2027](https://github.com/githubnext/projections/issues/2027),
[#2028](https://github.com/githubnext/projections/issues/2028),
[#2029](https://github.com/githubnext/projections/issues/2029),
[#2030](https://github.com/githubnext/projections/issues/2030),
[#2031](https://github.com/githubnext/projections/issues/2031),
[#2032](https://github.com/githubnext/projections/issues/2032),
[#2033](https://github.com/githubnext/projections/issues/2033),
[#2034](https://github.com/githubnext/projections/issues/2034),
[#2035](https://github.com/githubnext/projections/issues/2035) and
[#2041](https://github.com/githubnext/projections/issues/2041) as not planned,
linking here. The `preservation` family goes when the harnesses do; the
`composition` family stays.

**The built-ins gate.** It requires each built-in library to have an extension
test that composes a convention through the library's public API
([built-ins from public parts](../built-ins-from-public-parts.md), check (c)).
That requirement stays, as a separate check: it proves the parts are public and
compose in the built-in's language. Those tests stop calling the harness and
assert, in memory, what their convention adds. The preservation they assert
today moves to a `preserves` case, which the built-ins' runner runs once it has
moved onto `projections test extractors` ([settled](#settled-questions)). Until
then they keep the frozen harness, and `compose` isn't deprecated.

## Migration and compatibility

Every SDK but Ruby's and Swift's has shipped these helpers in a release
([what ships today](#what-ships-today)), so they're deprecated, not removed at
once ([0048](../../../.decisions/0048-deprecation-optional-before-1-0.md)), and
each only once what replaces it covers what its callers do:

| A caller that…                                                             | Moves to                                                                         |
| -------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| Runs `extract` on a fixture and compares a golden                          | An `extractor.test.yaml` case with a `snapshot`                                  |
| Asserts on parts of a fixture's extraction                                 | The case's `expect`, or a unit test of the stage that draws them                 |
| Asserts the exact set of IDs `compose` says the extension added            | `preserves` with `added`                                                         |
| Asserts, in its language, on both the built-in's and the extension's items | A unit test that runs both pipelines over one analysis and compares their graphs |
| Has an extractor that's slow to build (a Swift package)                    | A case; the build may be reused from the extractor cache from case to case       |

1. **Now**: freeze. No new checks, words or cases for the harnesses; the paused
   issues close and the `well-formed` family leaves the SDK suite. Nothing
   changes for a team.
2. **When `extractor.test.yaml` ships** (in `projections test extractors`, with
   `--case`, `--update` and `--keep`), and once first-party code no longer calls
   them: deprecate `fixtureRequest`, `matchGolden` and their equivalents in each
   SDK, in its language's way (`@deprecated` in TypeScript and PHP,
   `warnings.warn(DeprecationWarning)` in Python, `@deprecated` in Elixir), each
   note naming the replacement and linking the guide. Rust's fixture helpers
   aren't deprecated: they're removed once the Rust built-ins' tests have moved
   to cases, since only first-party tests use them.
3. **When `preserves` ships and the built-ins' extension tests have moved**:
   deprecate `compose`, `Preserve`, `Preservation.compose`, `ComposeAsync`,
   `flowstest.Compose` and Rust's `compose` (`[Obsolete]` in .NET, `@Deprecated`
   in Java, `// Deprecated:` in Go, `@available(*, deprecated)` in Swift if it
   has shipped by then).
4. **When TypeScript and Python keep subject anchors per request**: deprecate
   `isolated`.
5. Each deprecation's pull request opens its removal's tracking issue, and the
   release notes list it under behavior changes, as 0048 requires. Removal comes
   in a later release, closing its issue.

Every step waits for first-party callers: each helper is deprecated only once no
first-party code calls it (0009).

**Ruby and Swift** never shipped them: the owner decided their testing helpers
don't ship in 0.15.0, and they're removed before it, with the release proofs
that used them (`changelog.d/1888.md` ran "an extractor and an extension test"
from the gem). Nothing to deprecate there.

## Docs to change

- [`docs/guides/test-an-extractor.md`](../../guides/test-an-extractor.md):
  rewritten for every SDK, not TypeScript alone. Unit tests first, with the
  TypeScript and Python examples above and a link to each SDK README's section;
  then extractor tests with `extractor.test.yaml`; then preservation. "Run it by
  hand" becomes `--keep`.
- [`docs/guides/write-an-extractor.md`](../../guides/write-an-extractor.md):
  section 3 splits `readTurbo` into a pure `parseTurbo` and a thin read; section
  8 points at both layers; the import table at section 1 drops the
  `/extractor/testing` row once it's deprecated.
- [`docs/design/proposals/extractor-sdks.md`](extractor-sdks.md): its
  [testing helpers](extractor-sdks.md#testing-helpers) section, the "Conformance
  harness" and "Testing helpers" rows of
  [where the SDKs differ](extractor-sdks.md#where-the-sdks-differ-today), the
  `preservation` row of the families table, and the tiers paragraph after it,
  all say they're superseded by this proposal.
- [`docs/design/extractor-stages.md`](../extractor-stages.md#conformance):
  conformance is the runner's `preserves`, with exceptions as descriptor data.
- [`docs/contracts/extractors.md`](../../contracts/extractors.md): the concept
  table's preservation row (generated from
  [`sdk-concepts-libraries.ts`](../../../packages/schemas/src/sdk-concepts-libraries.ts)),
  the `well-formed` family's bullet and the tiers table (generated); a section
  on the `extractor-tests` format, or a page of its own beside
  [comparator tests](../../contracts/comparisons.md#comparator-tests).
- [`docs/runner/commands.md`](../../runner/commands.md) and
  [`docs/runner/stdio-backend.md`](../../runner/stdio-backend.md): extractor
  tests in `projections test extractors`;
  [`docs/reference/cli.md`](../../reference/cli.md), regenerated, for `--case`
  and `--keep`.
- [`docs/contracts/definitions.md`](../../contracts/definitions.md): the folder
  layout gains `extractor.test.yaml` and `tests/`.
- [`docs/design/built-ins-from-public-parts.md`](../built-ins-from-public-parts.md):
  check (c)'s extension test, and preservation as a case.
- [`docs/guides/starlark-scripts.md`](../../guides/starlark-scripts.md): testing
  a script with `preserves`.
- Each SDK's README and reference page: a "Test it" section, and the testing
  package marked deprecated. TypeScript
  ([`README.md`](../../../packages/sdk/README.md)), Python
  ([`README.md`](../../../packages/cli/python/README.md)), Go (and
  [`requestflows`](../../../packages/extractors/sdk-go/requestflows/README.md)),
  .NET, Java, PHP, Ruby, Elixir and Swift.
- The agent skill,
  [`packages/cli/templates/SKILL.md`](../../../packages/cli/templates/SKILL.md):
  how to test an extractor, in the authoring guidance.

## Order of work

1. Close the paused issues, freeze the harnesses, and take the `well-formed`
   family out of the SDK suite (its cases stay as an Engine test). Ruby's and
   Swift's testing helpers are removed before 0.15.0.
2. Extractor tests in `projections test extractors` (after the `test` command of
   [0121](https://github.com/githubnext/projections/blob/agorischek-cli-verification/.decisions/0121-check-validates-test-runs-tests.md)):
   the schema, `--case`, `--keep` and `--update`, fixtures left out of the
   digest, with the contract and guide pages. Before it, the runner changes the
   [feasibility check](#feasibility-check-preparation) found: skips decided
   before preparing, typed codes for a failed prepare step and an offline
   refusal, a Node case's own install, and certificate variables for declared
   steps. A changelog fragment: teams will notice. Then deprecate the fixture
   and golden helpers.
3. The Engine's preservation function, `preserves`, and exceptions in built-in
   descriptors. The Rust SDK's `testing::compose` calls it.
4. TypeScript and Python: a failure that is an error, and subject anchors and
   warnings on the request. Then deprecate `isolated`.
5. Move the built-ins' cases onto `projections test extractors`, with a record
   that supersedes
   [0065](../../../.decisions/0065-end-to-end-tests-are-data-cases.md) (the
   format already expresses expected failures, expected warnings and
   before/after comparisons); move the built-ins' extension tests; then
   deprecate `compose` and its equivalents, and remove Rust's fixture helpers.
6. Remove each deprecated helper in a later release, closing its issue, and the
   `preservation` family with the harnesses.

Steps 2, 3 and 4 are independent. Step 1 needs nothing but this proposal's
acceptance. The [feasibility check](#feasibility-check-preparation) has
confirmed step 2's format.

## Alternatives considered

- **Finish #2027 to #2041.** The eight remaining harnesses report the Engine's
  first problem in its words. It's 258 cases of work, repeated on every Engine
  change, and it still leaves out domain validation, the real request and the
  real process: the result would be ten more faithful copies of a check a team
  gets anyway.
- **Give every SDK the Engine** (a native library or Wasm module), so the
  harness calls the real validation. It breaks 0111 for every SDK but Rust and
  TypeScript, and the CLI already is the Engine, installed.
- **Keep the in-process layer as "fast integration tests".** What it saves is
  starting a process and, for a compiled extractor, a build, which a run does
  once. What it costs is a pass that doesn't mean the extractor works. A team
  that wants speed writes unit tests, which are faster still.
- **Keep a thin `compose` in each SDK, without its validation**: the item diff
  and the rerun, with language-native assertions on both results. Its real
  appeal is those assertions, not speed. A unit test gets them by comparing two
  graphs over one analysis, with no helper; a case gets the same check on real
  runs with `preserves`. A thin `compose` would still be a copy per SDK, run on
  a hand-made request.
- **A thin wrapper per SDK** that runs `projections test --json` and reports
  each case as a test in the language's runner. Not now: it is ten small
  packages again, and the CLI's exit status and JSON already work in every test
  script and CI job. If teams ask, `projections test` gets an export instead:
  JUnit XML, which nearly every CI system and editor reads, and optionally CTRF;
  `projections.test` stays the canonical document.
- **Each team's own test framework** (Jest, pytest, xUnit, JUnit) running
  extractor cases. Considered and rejected for now: Starlark scripts and the
  built-ins for formats with no language have no framework to run in; the format
  would fragment into one dialect per framework; and preparation would happen
  outside the runner, so a case would no longer run the extractor as Projections
  runs it. If it's wanted later, the middle path is an SDK function that runs a
  case file after the team's own setup, with the runner still doing the
  extraction and the Engine still judging it.
- **The built-ins' case format for teams** (a directory per case with
  `case.yaml` and `expected*.json`,
  [0065](../../../.decisions/0065-end-to-end-tests-are-data-cases.md)). Close,
  and its outcome files would work, but a team's definition already exists, so
  `case.yaml` would hold little, and the beside-the-definition `*.test.yaml`
  files, with partial expectations and `--update`, are what a team already knows
  from comparator and rule tests.

## Settled questions

The owner settled every question this proposal raised.

- **A flag or a command?** Settled by
  [0121](https://github.com/githubnext/projections/blob/agorischek-cli-verification/.decisions/0121-check-validates-test-runs-tests.md)
  and the
  [CLI verification proposal](https://github.com/githubnext/projections/blob/agorischek-cli-verification/docs/design/proposals/cli-verification.md):
  extractor tests run with `projections test extractors`. There's no `--tests`
  flag on `check`.
- **Should plain `projections check` run extractor tests?** No. `check`
  validates and runs nothing; plain `projections test --trust` runs extractor
  tests beside comparator and rule tests.
- **Ruby's and Swift's testing helpers before their first release.** They don't
  ship in 0.15.0, and they're removed before it.
- **How the built-ins' cases run `preserves`.** `extractor.test.yaml` expresses
  expected failures, expected warnings and before/after comparisons from its
  first version. Then the built-ins' runner moves onto
  `projections test extractors`, keeping its toolchain skip and fail policy
  (`PROJECTIONS_REQUIRE_TOOLCHAINS`) and its placeholders, with a record that
  supersedes
  [0065](../../../.decisions/0065-end-to-end-tests-are-data-cases.md). Until
  then the built-ins' extension tests keep the frozen harness, and `compose`
  isn't deprecated.
- **`fixtureRequest` as an aid for testing a read step.** Dropped. Reading
  splits into a pure parse, which unit tests call, and a thin read through the
  request, which extractor tests cover.
- **Where a preservation exception is declared.** As data: in the built-in's
  descriptor for its own documented exceptions (which a program baseline names
  with `exceptionsOf`), and in a case's `except`, with a required `reason`.
  Never as code.
- **A per-SDK wrapper, so cases show in each language's test runner.** None for
  now. If teams ask, `projections test` gets an export: JUnit XML for reach, and
  optionally [CTRF](https://ctrf.io); `projections.test` stays canonical.
- **Cases that need preparation.** In scope from the first version, not
  deferred: a case runs its definition's `execution.prepare` steps in its copy,
  under `--trust`, exactly as a real run does, and is listed as skipped without
  trust ([how a case runs](#how-a-case-runs)). The owner's concern, recorded:
  extractors differ from comparators in needing preparation. Teams' own test
  frameworks were considered and rejected for now
  ([alternatives](#alternatives-considered)). The
  [feasibility check](#feasibility-check-preparation) confirmed the format, with
  the runner changes it lists.
- **The Rust SDK's fixture helpers.** Removed once the Rust built-ins' tests
  (such as
  [`terraform-configuration`'s](../../../packages/extractors/terraform-configuration/tests/extend.rs))
  have moved to cases, with no deprecation period in between.
- **Extractor test cases in VS Code's Testing view.** One item per case, like
  comparator and rule cases, once the CLI side ships.

## Feasibility check: preparation

Before the `extractor.test.yaml` format was final, a one-off check ran a
definition's preparation as a case would, on four built-ins that differ in what
they need. Each had a small synthetic fixture (0015): a two-commit repository
with an `environment.json` whose prepare steps the definition names. The check
extracted the commit that isn't checked out, so the runner prepared a temporary
copy
(`projections show <commit> -p <id> --trust --json --no-cache --workspace fresh`),
and compared that with the same commit extracted in place after the same steps.
It ran in a cloud sandbox, with the CLI built from `main` and the .NET 10 SDK, a
JDK with Maven, and Node installed there.

### Results

| Built-in                | Prepare steps                                                                     | Only in the copy                                                   | Matches in place                  | Preparation, cold / warm | Whole extraction, cold / warm   | `--offline`                                      | Without `--trust`                                                                                                                                       | A failing step                                                         |
| ----------------------- | --------------------------------------------------------------------------------- | ------------------------------------------------------------------ | --------------------------------- | ------------------------ | ------------------------------- | ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| `prisma-schema`         | None, even when the definition names one (`access: files`; read from Git objects) | Yes: no copy at all                                                | Yes, in all eight runs            | —                        | 0.4 to 0.5 s                    | Same result                                      | Same result                                                                                                                                             | Ignored                                                                |
| `typescript-public-api` | `npm ci --ignore-scripts`                                                         | Yes; outside it only the npm cache and the CLI's own caches        | Yes                               | 0.6 s / 0.4 to 0.5 s     | 6.7 s / 5.4 s (4.8 s in place)  | Warm cache: same result. Cold: the step fails    | `TRUST_REQUIRED` (since [#2123](https://github.com/githubnext/projections/pull/2123); when checked, it ran unprepared and failed as `EXTRACTOR_FAILED`) | `ERROR`, naming the step and its log                                   |
| `efcore-schema`         | `dotnet restore --locked-mode`                                                    | Yes; outside it the NuGet cache (92 MB) and .NET's telemetry files | Yes, and also with no step at all | 2.0 s / 1.2 s            | 9.5 s / 6.3 s (5.2 s in place)  | Refused, after preparing: it has no offline mode | `TRUST_REQUIRED`                                                                                                                                        | `ERROR`, naming the step                                               |
| `spring-di`             | `mvn dependency:resolve process-classes`                                          | Yes; outside it `~/.m2` (39 MB)                                    | Yes, and also with no step at all | 20.2 s / 2.7 to 3.0 s    | 26.8 s / 9.1 s (6.0 s in place) | Refused, after preparing: it has no offline mode | `TRUST_REQUIRED`                                                                                                                                        | `ERROR`, but its quoted log tail is Maven's boilerplate, not the cause |

Timings are wall clock on two cores with a fast network.

### What holds

- **Preparation in a case's copy works.** For every built-in, the prepared
  copy's extraction matched the in-place one, and nothing was written to the
  fixture or the checkout. What's written outside is the package managers'
  caches and the CLI's own, as in any run.
- **Per case is affordable.** Warm preparation took 0.4 to 3 s, against 5 to 6 s
  for the extractor's own run; the one expensive run was `spring-di` cold (about
  20 s, once per machine).
- **The format needs no case-level `prepare` override.** A case runs its
  definition's steps; nothing in the check called for a case to change them.

### What changes

Five findings change the proposal, and four of them need runner work before step
2 of the [order of work](#order-of-work) ships:

1. **Offline is the run's choice, not every case's.** `efcore-schema` and
   `spring-di` refuse `--offline` outright ("have no offline mode: set
   inputs.snapshot"), so cases that always ran offline would never run for them.
   Cases follow the run: with `--offline`, a case whose extractor or steps need
   the network is listed as skipped, with that reason.
2. **A case decides to skip before it prepares.** Today the runner prepares and
   then refuses an offline run, and `--offline` doesn't stop declared steps'
   network use: `dotnet restore` downloaded 92 MB and Maven 39 MB under it.
   `test extractors` decides each case's skip (offline, trust) from the
   definition before running any step, and the runner gains the same order.
3. **Skips and failures have typed codes.** A failed prepare step and an offline
   refusal are both an untyped `ERROR` today. Without trust, every built-in the
   check covered that runs code now stops with `TRUST_REQUIRED`:
   `typescript-public-api` ran unprepared and failed as `EXTRACTOR_FAILED` when
   it was checked, and requires `--trust` since
   [#2123](https://github.com/githubnext/projections/pull/2123). The runner
   gains codes for a failed prepare step and an offline refusal, a case that
   needs preparation is skipped up front without trust, and a failed step's
   report quotes the lines that say why, not only its last lines.
4. **A Node case installs its fixture's packages.** With
   `execution.prepare: []`, the runner's own install of a commit's Node packages
   didn't fire, because the fixture's lockfile matched the checkout's, so the
   case borrowed the checkout's (absent) `node_modules`. Whether a case passes
   mustn't depend on the developer's checkout, so a case whose extractor reads
   Node packages always installs its fixture's own, unless a declared step does.
5. **Declared steps get the machine's certificate settings.** The runner's own
   install passes `NODE_EXTRA_CA_CERTS` and declared steps don't, so behind a
   TLS-intercepting proxy a declared `npm ci` failed until the fixture's
   `environment.json` named the variable. A machine's settings don't belong in
   the repository: declared steps get the same certificate variables the
   runner's own install does
   ([`environment/run.rs`](../../../packages/cli/src/environment/run.rs),
   [`runtime/install.rs`](../../../packages/cli/src/runtime/install.rs)).

Two smaller points:

- **Cases of one fixture may share a prepared copy**, when they need the same
  preparation: the same selected steps and the same Node installs. Those
  installs can depend on a case's inputs, since the runner finds the lockfiles
  that govern them from the paths `inputs` name
  ([`runtime/install.rs`](../../../packages/cli/src/runtime/install.rs)), so two
  cases that select different subprojects share a copy only after each one's own
  installs have run in it. The `worktree` strategy already shows the saving
  (`spring-di` 9.3 s, then 6.3 s). It's an optimization, not part of the format.
- **Some built-ins don't need a step.** `efcore-schema` and `spring-di` restore
  or build what they read themselves, and extracted the same with no step; a
  step only warms the caches the definition's environment grants. The guide says
  so, so a team doesn't add steps it doesn't need.

The check also found two problems with the install guide in a sandbox: GitHub's
"latest release" redirect didn't redirect, and `gh attestation verify --bundle`
couldn't reach Sigstore's trust roots. Both are outside this proposal.
