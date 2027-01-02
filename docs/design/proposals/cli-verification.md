# Proposal: names for what the CLI verifies

Status: **decided** ([decided](#decided),
[settled questions](#settled-questions)), and recorded in
[0121](../../../.decisions/0121-check-validates-test-runs-tests.md). The first
release of the [migration](#migration) is implemented (in githubnext/projections
pull requests #2266, #2280 and #2293), and the later releases are scheduled in
[`.deprecations.yaml`](../../../.deprecations.yaml) (`check-runs-tests`,
`check-all`, `mcp-run-comparator-tests`). Under decision 0204 (projections run
like a test runner, and `--trust` is deprecated), `test` has no trust gating, so
the trust bullet for `test` below no longer applies. It precedes, and settles
the first two open questions of, the
[extractor testing proposal](extractor-testing.md).

When the CLI got `projections check`, it verified a definition, an extraction
and a renderer. Since then the set has grown: comparator tests, structural rules
and their tests, determinism, scope and own-files audits, parity with CI,
renderer checks in a headless browser, and now proposed extractor tests. They
all sit under one verb, `check`, and they differ by orders of magnitude in what
they run and how long they take. Some read a document in memory in a tenth of a
second. Some run the repository's own code four times. Some start a browser and
take three minutes.

"Check" suggests the first kind: like a type check, fast, judging what's
written, safe to run on every save. It doesn't comfortably cover running an
extractor, which can be slow and write to disk, or driving a browser. This
proposal catalogs everything the CLI verifies today (part 1) and proposes names
and command structure that say what each kind costs (part 2).

## Contents

- [Recommendation in brief](#recommendation-in-brief)
- [Settled decisions this touches](#settled-decisions-this-touches)
- [Part 1: what the CLI verifies today](#part-1-what-the-cli-verifies-today)
- [What the catalog shows](#what-the-catalog-shows)
- [Part 2: names](#part-2-names)
- [Migration](#migration)
- [Settled questions](#settled-questions)

## Recommendation in brief

Name each kind of verification by what it does, and match the command to its
files' names:

| Command                                                                                | What it does                                                                                                                                                                  | Runs test cases or code? | Needs `--trust`?                                                                                              | Takes                            |
| -------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ | ------------------------------------------------------------------------------------------------------------- | -------------------------------- |
| `projections check`                                                                    | Validates: definitions, rules files and comparator files, renderer manifests and bundles, a supplied extraction and its rules                                                 | Neither                  | Never                                                                                                         | About a second                   |
| `projections test [KIND...]`, each `comparators`, `rules`, `extractors` or `renderers` | Runs every `*.test.yaml` and everything that runs code: comparator and rule tests, the working tree's extraction and its audits, extractor tests, renderer tests in a browser | Yes                      | For repository code, a built-in's program or tool; without it, runs what needs none and lists what it skipped | Milliseconds per case to minutes |
| `projections enforce`                                                                  | Judges a revision's extraction by its structural rules (unchanged)                                                                                                            | When it extracts         | When it extracts                                                                                              | As its extraction                |
| `projections validate`                                                                 | Validates a saved document (unchanged)                                                                                                                                        | Neither                  | Never                                                                                                         | A tenth of a second              |
| `projections doctor`                                                                   | Diagnoses what this machine needs (unchanged)                                                                                                                                 | Probes toolchains only   | Never                                                                                                         | Seconds                          |

`check` keeps its name and narrows to validation, which is what the word
promises: it runs no test cases, extractor, build or browser. A file named
`*.test.yaml` is run by `projections test`, as `cargo test` runs a crate's tests
while `cargo check` only checks that it compiles. Extractor tests land in
`projections test extractors`. A team's pipeline is `projections check`, then
`projections test --trust` (`check --static` during the migration). The
narrowing is a behavior change, so it comes in three releases: first `test`
arrives and `check` warns about each step that's moving; then a bare `check`
fails, asking for `--static` or `--all` (today's whole run), so an unchanged
script can't pass on less; last, a bare `check` means `--static`, and still
names the tests it doesn't run
([0048](../../../.decisions/0048-deprecation-optional-before-1-0.md)).

## Settled decisions this touches

- [0016](../../../.decisions/0016-like-a-test-runner.md) Projections runs code,
  like a test runner. Running an extractor is normal; this proposal names it
  plainly, as `test`.
- [0098](../../../.decisions/0098-programs-need-trust-per-input.md) A built-in
  runs a program only with `--trust`. Trust stays per extractor and per input: a
  built-in that only reads files needs none, under any verb.
- [0040](../../../.decisions/0040-no-surprise-network-use.md) Network use is
  never a surprise. No verb here adds network use; what goes online today stays
  behind its flag, input or setting.
- [0048](../../../.decisions/0048-deprecation-optional-before-1-0.md)
  Deprecation is optional before 1.0, and each shipped deprecation has a removal
  issue. Every move below is a deprecation with an issue.
- [0041](../../../.decisions/0041-ci-flag-becomes-remote.md) The precedent for
  renaming a CLI flag: the old name kept as a hidden alias with a note for one
  minor version. Narrowing what a command does is a bigger change than a rename,
  so this proposal keeps the old behavior reachable longer.
- [0012](../../../.decisions/0012-additive-schemas.md) Additive schemas. A
  `projections.test` document would be new; `projections.check` keeps its shape,
  with fewer steps.
- [0002](../../../.decisions/0002-runs-last-in-ci.md) and
  [0003](../../../.decisions/0003-ci-job-projects-own-commit.md) Projections
  runs last in CI, and a CI job projects only the commit it checked out. The
  Action keeps extracting and enforcing and runs no tests; `test` in CI examines
  only the checked-out commit and fixtures.
- [0065](../../../.decisions/0065-end-to-end-tests-are-data-cases.md) Built-ins'
  end-to-end tests are data cases run through the CLI. Their runner keeps
  calling `show` and `compare` as it does.
- [0014](../../../.decisions/0014-failing-check-is-evidence.md) A failing check
  is evidence. Moving a step never drops it: every step in part 1 lands in
  part 2.
- The [structural verification](verification-proposal.md) proposal, implemented,
  settled its vocabulary: a team writes **rules**, enforcing them judges an
  extraction, what they find are **violations**, the result's severity is its
  **enforcement**, and `rules.test.yaml` holds **rule tests**. Those names stay,
  whichever command runs them. Its guide also draws the line this proposal draws
  for the CLI:
  "[Tests run code and observe what it does](../../guides/structural-verification.md).
  Structural verification inspects a model". Because "verification" names
  structural rules there (`projections.verification`), this proposal doesn't use
  it as an umbrella verb.

## Part 1: what the CLI verifies today

### How to read the tables

**Runs** says what an item does to reach its answer, from cheapest to dearest:

- **Data**: judges what's already in memory: a document, a definition, an
  extraction.
- **Reads**: reads the repository's files or Git, and may interpret its rules or
  comparator in their sandbox, but runs no program of it.
- **Runs code**: runs an extractor (repository code, for a custom one, or a
  built-in's program), a renderer build, or a toolchain probe.
- **Browser**: drives a headless Chrome, Chromium or Edge.
- **Network**: goes online. Today that's behind `--remote` or the
  configuration's `remote`, an input that declares it, a partial clone's fetch,
  or the Action's uploads
  ([0040](../../../.decisions/0040-no-surprise-network-use.md)).

**Speed** is a whole-command sample where it says _measured_: the v0.14.0
release binary on an Apple silicon Mac, on this repository's own projections,
wall clock, with the flags given. Other speeds are _estimated_ from what the
item runs. One extraction took 1.6 to 1.9 s here (_measured_, `show --json` of
the built-in `workspace-dependencies` with `--no-cache` and of the custom Node
extractor of `decisions` with `--trust`); a toolchain extractor that loads a
.NET solution or a Go module can take minutes (_estimated_).

### The steps of `projections check`

In the order they run
([`check/projection.rs`](../../../packages/cli/src/check/projection.rs)). A
`fail` makes the document's `ok` false and the exit status nonzero; `warn` and
`skip` don't.

| Step (ID)                             | What it verifies                                                                                                                                                                                                                                   | Runs                                                                                                       | Side effects                                                                  | `--trust`                                                                                                           | Speed                                                                                                                                                                                                                                                                                                   | When it runs                                                                                                                                                           |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Definition (`definition`)             | The working tree's definition is valid                                                                                                                                                                                                             | Reads                                                                                                      | None                                                                          | No                                                                                                                  | Part of the 1.2 s below                                                                                                                                                                                                                                                                                 | Always                                                                                                                                                                 |
| Extraction (`extract`)                | The working tree extracts; the Engine validates and normalizes it; declared inputs exist. With `--from`, that the supplied extraction is this projection's, and valid                                                                              | Runs code (one extraction); with `--from`, Data                                                            | Extraction cache, generation store                                            | For a custom extractor, or a built-in's program ([0098](../../../.decisions/0098-programs-need-trust-per-input.md)) | One extraction; with `--from`, milliseconds                                                                                                                                                                                                                                                             | Default; skipped when `--scenario` names only package scenarios                                                                                                        |
| Determinism (`determinism`)           | A rerun gives the same extraction, up to declared `volatile` fields                                                                                                                                                                                | Runs code (one uncached extraction)                                                                        | As `extract`                                                                  | As `extract`                                                                                                        | One extraction                                                                                                                                                                                                                                                                                          | Default; warns on a difference, fails with `--strict-determinism`; not for `observed` extractions or `--from`                                                          |
| Scope (`scope`)                       | Extracting only the effective scope (declared or inferred) gives the same extraction                                                                                                                                                               | Runs code (a fresh full extraction and a scoped one)                                                       | Records or removes the scope as verified, in a persistent file the cache uses | As `extract`                                                                                                        | Two extractions                                                                                                                                                                                                                                                                                         | When there's an effective scope; not with `--from`; warns                                                                                                              |
| Own files (`own-files`)               | A custom extractor gives the same result from a copy holding only the definition's own files                                                                                                                                                       | Runs code (one more extraction)                                                                            | Temporary copy                                                                | Yes                                                                                                                 | One extraction, plus the copy                                                                                                                                                                                                                                                                           | Custom extractors, not `observed` or in a container; not with `--from`; warns                                                                                          |
| Data churn (`data`)                   | `data` holds no fields that change when unrelated items do (counts, external lists, line numbers)                                                                                                                                                  | Data (a heuristic)                                                                                         | None                                                                          | No                                                                                                                  | Milliseconds (_estimated_)                                                                                                                                                                                                                                                                              | Custom extractors, when it finds a suspect field; warns                                                                                                                |
| Comparison (`compare`)                | `HEAD` and the working tree compare under the working tree's definition                                                                                                                                                                            | Runs code (both sides, which the cache may serve), then Data                                               | Extraction cache                                                              | As `extract`                                                                                                        | Up to two extractions                                                                                                                                                                                                                                                                                   | Default; warns when `HEAD` can't be extracted; skipped with `--from` or no commits                                                                                     |
| Parity (`parity`)                     | A local extraction of a commit matches CI's artifact for it                                                                                                                                                                                        | Runs code; reads an artifact; Network with `--remote`                                                      | A downloaded artifact                                                         | As `extract`                                                                                                        | One extraction, plus the artifact                                                                                                                                                                                                                                                                       | Only with `--parity REV`; skips without a matching artifact, warns on drift, fails on errors                                                                           |
| Comparator tests (`comparator-tests`) | Each case's comparison meets its expectations and snapshots                                                                                                                                                                                        | Reads (the sandboxed interpreter over fixtures); a `{revision}` case runs code                             | `--update` writes snapshot files                                              | A `{revision}` case needs what its extraction needs, and skips without it                                           | Milliseconds per case (_estimated_; 4 cases ran inside the 1.2 s below)                                                                                                                                                                                                                                 | Default for a custom comparator; `--update`, `--coverage`; warns when a comparator has no tests                                                                        |
| Rule tests (`rule-tests`)             | Each case passes, and every rule fires and has a conforming witness                                                                                                                                                                                | Reads (the rules interpreter over fixtures)                                                                | None                                                                          | No                                                                                                                  | Milliseconds per case (_estimated_; 2 cases ran inside the 1.2 s below)                                                                                                                                                                                                                                 | When the projection has rules; warns when they have no tests                                                                                                           |
| Structural rules (`rules`)            | The extraction (the working tree's, or the supplied one) meets the projection's rules                                                                                                                                                              | Data                                                                                                       | None                                                                          | No                                                                                                                  | Milliseconds (_estimated_; 15 rules ran inside the 1.2 s below)                                                                                                                                                                                                                                         | When the projection has rules and something was extracted; its enforcement says pass, warn or fail                                                                     |
| Renderer (`renderer`)                 | The renderer's bundle exists, its manifest is valid, and it's no older than its sources                                                                                                                                                            | Reads; with `--trust`, Runs code to build a custom renderer that declares a build, even with `--no-render` | The build's output; a single-document renderer's bundle in the per-user cache | To build                                                                                                            | Milliseconds; a build, seconds to minutes (_estimated_)                                                                                                                                                                                                                                                 | Always                                                                                                                                                                 |
| Renderer package (`renderer-package`) | A renderer package's SDK dependency matches the CLI                                                                                                                                                                                                | Reads                                                                                                      | None                                                                          | No                                                                                                                  | Milliseconds (_estimated_)                                                                                                                                                                                                                                                                              | When it finds a mismatch; warns                                                                                                                                        |
| Diff mode (`diff`)                    | The renderer has a diff mode                                                                                                                                                                                                                       | Reads                                                                                                      | None                                                                          | No                                                                                                                  | Milliseconds (_estimated_)                                                                                                                                                                                                                                                                              | When the renderer's modes are known; warns without one                                                                                                                 |
| Renderer checks (`render`)            | The renderer meets the built-in renderer checks (about sixty, from `opens-fitted` to `changes-shown`, [listed here](../../../packages/renderers/testing/checks.md)) on the working tree, `HEAD` → working tree, and its package's `scenarios.json` | Browser; Runs code for a custom renderer                                                                   | Temporary scenario files                                                      | For a custom renderer                                                                                               | Minutes (_measured_: 186 s for `check -p workspace-dependencies --json`, two scenarios of a 933-entity graph with all checks; 25 s for `--scenario working-tree --only palette`); per scenario, bounded by `--timeout` (default 120 to 900 s, [`budget.rs`](../../../packages/cli/src/check/budget.rs)) | Default; skipped by `--no-render` or without a browser; `--scenario` and `--only` narrow it; advice and inconclusive results warn, a check that runs out of time fails |
| Image (`png`)                         | The working tree draws to a PNG                                                                                                                                                                                                                    | Browser                                                                                                    | Writes the new file                                                           | For a custom renderer                                                                                               | Seconds (_estimated_)                                                                                                                                                                                                                                                                                   | Only with `--png FILE`, which conflicts with `--no-render` and `--scenario`                                                                                            |

Whole-command samples (_measured_):

| Command                                                           | Took  | What ran                                                                                                                |
| ----------------------------------------------------------------- | ----- | ----------------------------------------------------------------------------------------------------------------------- |
| `check -p decisions --trust --no-render --from saved.json --json` | 1.2 s | Definition, the supplied extraction, comparator tests (4), rule tests (2), rules (15), renderer, renderer package, diff |
| `check -p workspace-dependencies --no-render --no-cache`          | 6.2 s | A built-in: three extractions (extract, determinism, `HEAD`), rule tests (6), rules (3)                                 |
| `check -p decisions --trust --no-render --no-cache --json`        | 7.4 s | A custom Node extractor: extract, determinism, own files, `HEAD`, then the steps of the first row                       |
| `check -p workspace-dependencies --json`                          | 186 s | The 6.2 s run, plus renderer checks on two scenarios                                                                    |

### Other commands and flags

| Item                                                                                 | What it verifies                                                                                                                                                                                                                                                                                              | Runs                                                                                                                   | Side effects                                                                                        | `--trust`             | Speed                                                            |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- | --------------------- | ---------------------------------------------------------------- |
| `validate FILE` ([`authoring.rs`](../../../packages/cli/src/commands/authoring.rs))  | A saved extraction (or an extractor's raw output), comparison or scenarios document is valid, with the files a scenarios document names; with `--comparator`, a comparison reproduces                                                                                                                         | Data, or Reads for a scenarios document's files                                                                        | None                                                                                                | No                    | 0.07 to 0.11 s (_measured_, a saved extraction)                  |
| `enforce [REVISION]` ([`enforce.rs`](../../../packages/cli/src/commands/enforce.rs)) | A revision's extraction meets its projections' rules; `--strict` fails an inconclusive rule                                                                                                                                                                                                                   | Runs code (extracts the revision), then Data; with `--from FILE`, Data, under the rules of the commit the file records | `--record` (with `--add`) rewrites rules files; `--sarif`, `--output` write files; extraction cache | When it extracts      | 1.0 s with `--from`; 1.6 s with a cached extraction (_measured_) |
| `show --all` ([`batch.rs`](../../../packages/cli/src/runtime/batch.rs))              | Extracts every projection and attaches, to each with rules, what enforcing them found; it doesn't fail on a violation itself                                                                                                                                                                                  | Runs code, then Data                                                                                                   | `--sarif`, `--output` write files                                                                   | When it extracts      | One extraction per projection                                    |
| `show --from FILE`, `compare --before-extraction … --after-extraction …`             | The Engine validates the documents; a comparison's claims are checked against both extractions, so a comparator can't hide or invent a change ([comparators](../../guides/comparators.md))                                                                                                                    | Data (the comparator in its sandbox)                                                                                   | None, unless asked to draw                                                                          | No                    | Milliseconds to seconds (_estimated_)                            |
| `compare REV..REV`, `bookmark run`                                                   | As above, after extracting both revisions                                                                                                                                                                                                                                                                     | Runs code, then Data                                                                                                   | Extraction cache                                                                                    | When it extracts      | Two extractions                                                  |
| `--artifact DIR` (with `--remote`)                                                   | A CI artifact's manifest and attestation (`gh attestation verify`) before it's trusted as a commit's official extraction                                                                                                                                                                                      | Reads; Network                                                                                                         | None                                                                                                | No                    | Seconds (_estimated_)                                            |
| `pr`                                                                                 | Reviews a pull request without running its code: fetches its commits and compares its merge base with its head, reusing CI's artifacts                                                                                                                                                                        | Reads; Network; Runs code only for what isn't in an artifact and the trust given                                       | Fetched commits, downloaded artifacts                                                               | For what it runs      | Seconds to minutes (_estimated_)                                 |
| `doctor` ([`doctor.rs`](../../../packages/cli/src/doctor.rs))                        | What this checkout needs: Git, definitions, the environment and its prepare steps, toolchains, workspaces, custom renderers, a browser                                                                                                                                                                        | Reads; probes toolchains (such as `java -version`), never repository code                                              | None                                                                                                | No                    | 4.5 to 5.6 s (_measured_)                                        |
| `prepare`                                                                            | Runs the environment's prepare steps when their key files changed, failing on a step that fails                                                                                                                                                                                                               | Runs code                                                                                                              | The steps' outputs                                                                                  | Yes                   | The steps                                                        |
| `list` ([`list.rs`](../../../packages/cli/src/commands/list.rs))                     | Which projections apply, and which definitions are invalid                                                                                                                                                                                                                                                    | Reads                                                                                                                  | None                                                                                                | No                    | 3.0 s warm, 9.6 s cold (_measured_)                              |
| `explore` (with `--sweep`)                                                           | Which built-ins apply and whether they're ready; with `--sweep`, how they look on recent changes                                                                                                                                                                                                              | Reads; `--sweep` runs code                                                                                             | None                                                                                                | For what a sweep runs | Seconds; a sweep, minutes (_estimated_)                          |
| `adopt`                                                                              | Writes the explored projections' definitions, after checking them, and bookmarks their best changes (three by default), sweeping recent changes itself when it must                                                                                                                                           | Reads; Runs code when it sweeps                                                                                        | Writes definitions and bookmarks                                                                    | For what a sweep runs | Seconds to minutes (_estimated_)                                 |
| `init`                                                                               | Writes a definition or a part of one, validating what it writes                                                                                                                                                                                                                                               | Reads                                                                                                                  | Writes the files it scaffolds                                                                       | No                    | Under a second (_estimated_)                                     |
| `migrate --dry-run`                                                                  | What the flat-layout migration would move                                                                                                                                                                                                                                                                     | Reads                                                                                                                  | None                                                                                                | No                    | Under a second (_estimated_)                                     |
| Every command                                                                        | Definitions as they load ([`definitions.rs`](../../../packages/cli/src/runtime/definitions.rs)); every extraction, comparison and saved document the Engine reads ([`parse/extraction.rs`](../../../packages/engine/src/parse/extraction.rs), [`supplied.rs`](../../../packages/cli/src/runtime/supplied.rs)) | Data                                                                                                                   | None                                                                                                | No                    | Milliseconds (_estimated_)                                       |

The hidden `__extract` runs a built-in as an extractor process; it handles the
protocol rather than verifying anything.

### Other surfaces

| Surface                                                                                                                                                                                               | What it runs                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| MCP tools ([`tools/catalog.rs`](../../../packages/cli/src/tools/catalog.rs), [`checks.rs`](../../../packages/cli/src/tools/checks.rs))                                                                | `check`: the command's steps, with no browser unless `render: true`, and 60 s per renderer scenario; `run_comparator_tests`; `update_snapshots` (writes comparator snapshots); `prepare`; `sweep`                                                                                                                                                                                                                                                                                              |
| The stdio backend ([its API](../../runner/stdio-backend.md))                                                                                                                                          | `/api/comparator-tests/run` (sandboxed; `update` needs `--trust`), `/api/rule-tests/run`, `/api/enforce`, `/api/environment` (the environment's status, not the whole `doctor` report), `/api/prepare`                                                                                                                                                                                                                                                                                         |
| The VS Code extension's Testing view ([`test-items.ts`](../../../packages/integrations/vscode/src/test-items.ts), [`run-checks.ts`](../../../packages/integrations/vscode/src/testing/run-checks.ts)) | Calls the MCP `check` tool for one projection, without a browser, and lists its steps, comparator test cases and rule test cases together as tests; its rules step feeds the Problems panel                                                                                                                                                                                                                                                                                                    |
| The GitHub Action ([`action.yml`](../../../action.yml), [`cli-arguments.mjs`](../../../packages/integrations/github-action/src/cli-arguments.mjs))                                                    | Verifies the CLI it downloads (checksum and attestation), then runs `show --all <commit> --json --in-place` (with `--trust` and `--sarif` when asked), which extracts and attaches what enforcing rules found. Its `enforce` input (default true) fails the job on a rule, `fail-on-error` (default false) on a failed extraction; `snapshots` draws saved documents in a browser; it checks the artifact's limits; uploads (artifact, SARIF, attestation) use the network. It runs no `check` |

## What the catalog shows

1. **`check` holds four kinds of work.** Judgments of data (supplied
   extractions, data churn, rules), reads that interpret the team's rules and
   comparators in their sandbox (comparator and rule tests) or inspect files
   (definition, renderer, diff), runs of code (extract, determinism, scope, own
   files, compare, parity, a renderer build), and a browser (renderer checks,
   PNG). By cost they span three orders of magnitude: about a second for the
   first two, several seconds per extraction (three or four by default), minutes
   for the browser.
2. **The light part is already nearly separable.** `check --from FILE` replaces
   the working tree's extraction with the supplied one and skips the audits and
   the comparison, in 1.2 s here. It isn't static, though: it can still build a
   renderer, start a browser, run `--parity`, and extract the revisions
   comparator cases name. What's missing is a way to run only the light part,
   with a guarantee that it never runs code.
3. **Trust follows the same line.** Nothing in the light part needs `--trust`,
   except building a custom renderer; everything that runs repository code needs
   it.
4. **"Test" already means cases with expected outcomes.** Comparator tests and
   rule tests run in a sandbox, in milliseconds, yet they're tests in the
   ordinary sense: their files are `comparator.test.yaml` and `rules.test.yaml`,
   their formats `projections.comparator-tests` and `projections.rule-tests`,
   and VS Code's Testing view lists them as tests. The structural verification
   guide uses "test" for running code and observing it; a comparator or rule
   test runs the team's own rules, which are code of a kind, sandboxed.
5. **This repository's own tooling already splits it this way.** `tools check`
   is lint, typecheck and format, with no builds or tests; `tools test` runs
   tests ([AGENTS.md](../../../AGENTS.md)). Cargo (`check`, `test`), Go (`vet`,
   `test`) and TypeScript (`tsc --noEmit`, then a test runner) make the same
   split.

## Part 2: names

### Decided

The owner chose option 1, with one change from the draft: anything whose file
says "test" runs under `projections test`, even when it runs no program. In his
words, "if we have like comparator dot test dot yaml or whatever I wouldn't
expect the command to be called check when the file says test". So `check`
validates and runs no test cases, and `test` runs every `*.test.yaml` and
everything that runs code. That's Cargo's split: `cargo check` compiles and
reports errors without running anything, and `cargo test` runs the crate's
tests, its pure unit tests included. The options below are kept as considered,
with option 1 as decided.

### What a name should tell

- **Whether it runs test cases or code.** `check` runs neither: it needs no
  `--trust`, and a team can run it on every save, in a pre-commit hook or on a
  fork's pull request. `test` runs cases, and code when it's trusted.
- **What its files are called.** `comparator.test.yaml`, `rules.test.yaml` and
  `extractor.test.yaml` hold tests, so `projections test` runs them. Their names
  don't change.
- **Roughly what it costs.** About a second for `check`; milliseconds per case
  for comparator and rule tests; seconds per extraction; minutes in a browser.

### The kinds

| Kind                  | Items                                                                                                                                                                                     | Verb today                                 | Cost                                        |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ | ------------------------------------------- |
| Validation            | Definitions; that rules files and comparator files are valid; renderer manifests, bundle freshness, a renderer package's SDK version, diff mode; a supplied extraction and its rules      | `check`, `check --from`                    | About a second                              |
| Documents             | A saved extraction, comparison or scenarios document                                                                                                                                      | `validate`                                 | A tenth of a second                         |
| Sandboxed test cases  | Comparator tests (fixture cases, with coverage and snapshots), rule tests                                                                                                                 | `check`                                    | Milliseconds per case                       |
| Rules over a revision | Structural rules on a revision's extraction                                                                                                                                               | `enforce`, `show --all`, `check`'s `rules` | As the extraction, then milliseconds        |
| Extractor runs        | The working tree's extraction and its audits (determinism, scope, own files, data churn), the comparison with `HEAD`, parity, comparator `{revision}` cases, the proposed extractor tests | `check`                                    | Seconds per extraction, several extractions |
| Renderer runs         | A custom renderer's build, renderer checks over scenarios, images                                                                                                                         | `check`, `show`                            | Seconds to minutes                          |
| Environment           | Toolchains, workspaces, a browser                                                                                                                                                         | `doctor`                                   | Seconds                                     |

### Option 1, decided: `check` validates, `test` runs tests

- **`projections check`** validates, for every projection or those `-p` names,
  and runs no test cases: definitions; that rules files and comparator files
  load and type-check, even when they have no tests; renderer manifests, bundle
  freshness, a renderer package's SDK version and diff mode. With
  `-p ID --from FILE`, it judges a supplied extraction as the projection's, as
  today: identity, validity, declared inputs, data churn and rules. It never
  runs an extractor, a build or a browser, and takes no `--trust`. A stale
  custom renderer is reported with the command that builds it; a bundle a
  declared build hasn't produced yet is reported as pending, not failed, so a
  fresh checkout passes `check` and `test renderers` validates what it builds; a
  missing committed bundle still fails. Validating rules and comparator files
  without running their cases is new wiring: today that happens only on the way
  to running tests or enforcing rules
  ([`rules.rs`](../../../packages/cli/src/check/rules.rs),
  [`comparator_tests/step.rs`](../../../packages/cli/src/comparator_tests/step.rs)).
- **`projections test [KIND...]`** runs every `*.test.yaml` and everything that
  runs code. A kind is `comparators`, `rules`, `extractors` or `renderers`; give
  any number of them (`projections test comparators rules`), or none for all of
  them.
  - `comparators`: each `comparator.test.yaml`'s fixture cases, in the
    comparator's sandbox, with `--coverage`. A `{revision}` case extracts its
    revision, so it needs what that extraction needs.
  - `rules`: each `rules.test.yaml`'s cases, in the rules interpreter, and the
    check that every rule fires and has a conforming witness.
  - `extractors`: the working tree's extraction and the rules over it, the
    audits (determinism, scope, own files, data churn), the comparison with
    `HEAD`, `--parity`, and the proposed `extractor.test.yaml` cases.
  - `renderers`: a custom renderer's build, then the renderer checks over the
    working tree, `HEAD` and `scenarios.json` (`--scenario`, `--only`,
    `--timeout`, the browser options), or over `--from FILE`. With
    `--no-browser`, only the build, so a broken build still fails where no
    browser runs, as it does in `check --no-render` and VS Code's Testing view
    today.
  - **`--update`** rewrites snapshots, and only with a kind that has them named
    (`test comparators --update`, and `test extractors --update` once extractor
    tests exist), so it never writes files a person didn't ask about. Every file
    it writes is listed.
  - **Trust.** Trust belongs to each operation and what it needs, not to the
    kind ([0098](../../../.decisions/0098-programs-need-trust-per-input.md)).
    Without `--trust`, `test` runs what needs none: comparator fixture cases and
    rule cases (sandboxed), a built-in extractor that only reads files, and a
    built-in renderer on scenarios whose data needs no gated extraction. It
    lists everything it skipped and why (a custom extractor, a built-in's
    program or external tool such as Helm, a revision case whose extraction
    needs trust, a scenario that depends on one), so a run without trust is
    visibly partial. `--trust` lifts only the trust restriction; it doesn't
    override CI's restriction below or a missing browser.
  - **CI.** In a CI job, `test` examines only the checked-out commit and
    fixtures (0003). Before any revision-backed case runs, it resolves the
    revision to a commit and skips it, with a note, unless that's the commit
    checked out; `--parity` is skipped the same way. `HEAD`, and any revision
    that resolves to the checked-out commit, run in place, with what the job
    built, as the Action's `--in-place` does. Where an option or the checkout's
    state prevents that (container isolation runs on a read-only copy; a
    checkout may lack what its preparation recorded), the report says which,
    rather than quietly running on a copy. `check --all`, the compatibility mode
    below, is a way to keep today's gate while migrating, not a way to
    meet 0003.
  - It takes `-p`, `--json` and the execution options (`--container-image`,
    `--workspace`, `--remote`, …).
- **`enforce`**, **`validate`**, **`doctor`** stay as they are. **`--png`**,
  which only draws, moves to `show`, which already draws images, with `--from`
  too.
- **File names** don't change: `comparator.test.yaml`, `rules.test.yaml` and the
  proposed `extractor.test.yaml`, with their formats
  (`projections.comparator-tests`, `projections.rule-tests`).

A team's pipeline is then `projections check`, then `projections test --trust`
(`projections check --static` while the migration below is under way).

Its tradeoffs:

- For: the command matches its files' names, so a test file is run by `test`;
  `check` is safe anywhere, needing no trust, browser or cases; it matches Cargo
  and this repository's own `tools check` and `tools test`; extractor tests have
  an obvious home beside comparator and rule tests.
- Against: what today's `check` does changes, comparator and rule tests
  included, which needs a careful three-release migration; a team runs two
  commands where it ran one; comparator and rule tests, which take milliseconds,
  sit in the same command as minutes of renderer tests, so the kinds
  (`test comparators rules`) are the fast loop.

### Option 2: one `check`, tiered by flags

`projections check` runs only validation and the sandboxed tests by default, and
opts into more: `--extract` (extractor runs, audits, extractor tests) and
`--render` (renderer checks), with `--all` for today's behavior.

- For: one verb, one report, one JSON format; fewer documents to change; flags
  name the cost.
- Against: a command called `check` runs files called `*.test.yaml`, and
  `check --extract --render` calls running a program and driving a browser a
  check; a script's `projections check` silently does less, unless the default
  stays "all", which keeps the problem.

### Option 3: a verb per part

Group by what's verified, under nouns the CLI partly has
(`projections extractor list|view`): `projections extractor test`,
`projections renderer test`, `projections comparator test`,
`projections rules test`, and `check` for validation.

- For: each part's verification is found beside the part; a renderer team runs
  only `renderer test`.
- Against: up to five commands where a team wants two before it pushes;
  `extractor` today lists built-ins, not a team's extractors. Option 1's
  `test comparators` and `test renderers` give the same narrowing under one
  verb.

### Comparison

|                                     | Option 1 (decided): `check` and `test`  | Option 2: tiered `check`      | Option 3: per part                          |
| ----------------------------------- | --------------------------------------- | ----------------------------- | ------------------------------------------- |
| Command matches its files' names    | Yes                                     | No                            | Yes                                         |
| Verb says whether cases or code run | Yes                                     | Only through flags            | Mostly                                      |
| Commands a team runs before pushing | Two                                     | One                           | Up to five                                  |
| `check` safe without `--trust`      | Yes                                     | Yes, by default               | Yes                                         |
| Change to today's `check`           | It narrows, over three releases         | Its default narrows           | It narrows                                  |
| Comparator and rule tests           | `projections test comparators`, `rules` | `projections check`           | `projections comparator test`, `rules test` |
| Extractor tests                     | `projections test extractors`           | `projections check --extract` | `projections extractor test`                |
| Renderer checks                     | `projections test renderers`            | `projections check --render`  | `projections renderer test`                 |

### Verbs considered and not proposed

- **`verify`**: already names structural verification
  (`projections.verification`, the structural verification guide), and suggests
  a proof.
- **`lint`**: suggests style; only data churn is lint-like, and it needs an
  extraction.
- **`audit`**: suits determinism, scope, own files and data churn, which judge
  an extractor's hygiene rather than its output. It names that group of steps
  inside `test extractors` ("audits"), not a command.
- **Folding `validate` into `check FILE`**: `validate` has its own contract
  (standard input, `--quiet`, `--comparator`, raw extractor output, any of three
  document kinds), and the word fits it. It stays.

### Where extractor tests land

`extractor.test.yaml` runs with `projections test extractors`, and with plain
`projections test --trust`, beside comparator and rule tests. This settles the
[extractor testing proposal](extractor-testing.md)'s first two open questions,
which asked whether to add `--tests` to `check` and whether plain `check` should
run extractor tests: neither, since extractor tests run under `test`. The
draft's `--case`, `--keep` and `--update` (for extractor snapshots) become flags
of `test`. That proposal is to be revised to match; this note records the
settlement until then.

### The GitHub Action

The Action extracts the commit its job checked out and enforces rules
(`show --all`), and stays that way (0002, 0003): its `enforce` and
`fail-on-error` inputs keep their names, and it runs neither `check` nor `test`.
A team runs `projections check` and `projections test --trust` in its own test
job, as it runs its other tests, separate from the job that produces the
projection artifact. The CI setup guide says so.

## Migration

Over three releases, with the old behavior reachable until the last. A caller
that upgrades through the second release can't have a gate turn green unnoticed;
one that skips it gets the third release's reminder:

1. **The first release** adds `projections test` with its four kinds, and
   `check --static`, which runs only validation. Today's bare `check` keeps
   running every step, and each step that will move (comparator tests and rule
   tests included) says so, naming the `projections test` command that will run
   it. `check --all` arrives too, meaning exactly today's `check`. First-party
   callers switch in this release to `check --static` and `test`: the VS Code
   extension's Testing view and Problems panel, the MCP tools, the agent skill,
   the CI setup guide (`projections check --static`, then
   `projections test --trust`) and the guides. The MCP `check` tool gains a
   `scope` input: `all`, its default through the second release, keeps today's
   behavior, and first-party callers pass `static` or move to the `test` tool
   explicitly.
2. **The next minor release** makes the caller choose, so an unchanged script
   fails rather than passing on less. `check --static` runs only validation;
   `check --all` runs everything, as today. A bare `check` of a projection with
   steps that moved fails, naming `--static`, `--all` and the `projections test`
   command that runs those steps. A flag only `test` takes (`--trust`,
   `--update`, `--coverage`, `--strict-determinism`, `--parity`, `--scenario`,
   `--only`, `--timeout`, `--no-render`, `--browser`, `--browser-no-sandbox`,
   `--png`, the execution options) fails the same way, unless `--all` is given.
3. **A later release** makes a bare `check` mean `--static` (and the MCP tool's
   default `static`), keeps `--static` as an alias, and removes `--all`. From
   then on, a `check` that passes ends by naming each kind `test` has to run
   here (an extraction, a renderer, test files) and the command that runs it,
   and its document lists them as not run, so a caller that skipped the second
   release still sees what `check` no longer covers. The MCP tool in static mode
   rejects renderer inputs (`render`, `scenarios`, `checks`), naming the `test`
   call that takes them. Each step opens its removal issue (0048), and the
   release notes list it under behavior changes. A test per first-party caller
   shows that a failing comparator case, rule test, extractor, rule or renderer
   build still fails its gate after each step.

`check --all` is exactly today's `check`, so it can still run `--parity` and
extract the revisions comparator cases name; a CI job that uses it keeps what it
has today, and moves to `test`, which honors 0003 in CI, as the guide says.

| Today                                                                                            | Decided                                                                                                                                                                                                                                                                                                                                                                  |
| ------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `projections check`                                                                              | `projections check` and `projections test --trust`; `projections check --all` until its removal                                                                                                                                                                                                                                                                          |
| `-p ID`, `--json`                                                                                | On both commands                                                                                                                                                                                                                                                                                                                                                         |
| Comparator tests and rule tests in `check`                                                       | `projections test comparators` and `projections test rules`                                                                                                                                                                                                                                                                                                              |
| `projections check --update`, `--coverage`                                                       | `projections test comparators --update`, `--coverage`                                                                                                                                                                                                                                                                                                                    |
| `projections check --no-render`                                                                  | `projections check` and `projections test --no-browser`                                                                                                                                                                                                                                                                                                                  |
| `projections check --scenario S`, `--only C`, `--timeout N`, `--browser`, `--browser-no-sandbox` | `projections test renderers` with the same flags                                                                                                                                                                                                                                                                                                                         |
| `projections check --strict-determinism`, `--parity REV`                                         | `projections test extractors` with the same flags                                                                                                                                                                                                                                                                                                                        |
| `projections check --trust`, the execution options                                               | `projections test`                                                                                                                                                                                                                                                                                                                                                       |
| `projections check -p ID --from FILE`                                                            | Unchanged for the static judgments; to keep today's whole gate, also `projections test comparators rules -p ID`, and `projections test renderers -p ID --from FILE` for renderer checks on it                                                                                                                                                                            |
| `projections check --png FILE`                                                                   | `projections show --png FILE`                                                                                                                                                                                                                                                                                                                                            |
| `projections validate`, `enforce`, `doctor`                                                      | Unchanged                                                                                                                                                                                                                                                                                                                                                                |
| MCP tool `check` (VS Code calls it without a browser)                                            | `check` (validation) and a new `test` tool taking the kinds, with `browser: false` for VS Code                                                                                                                                                                                                                                                                           |
| MCP tool `run_comparator_tests`                                                                  | The `test` tool's `comparators` kind; kept as an alias for a release                                                                                                                                                                                                                                                                                                     |
| MCP tool `update_snapshots`                                                                      | Unchanged: a separate tool that previews the changes, writes only with a matching confirmation token, and only on a trusted backend ([`snapshots.rs`](../../../packages/cli/src/tools/authoring/snapshots.rs)); its follow-up points at the `test` tool's `comparators` kind instead of `run_comparator_tests`                                                           |
| VS Code's Testing view                                                                           | Unchanged routes for cases: the stdio backend's file- and case-scoped comparator and rule test runs (standalone comparator suites, rule witness coverage, the trusted snapshot-update profile) stay; projection steps come from `check` and `test`, whose diagnostics the Problems panel merges, so a validation-only run never clears outstanding structural violations |
| `projections.check` document                                                                     | Unchanged in shape, with the validation steps; `projections.test` is new                                                                                                                                                                                                                                                                                                 |

Docs to change: the generated [CLI reference](../../reference/cli.md) and
[commands](../../runner/commands.md); the
[comparator tests](../../runner/stdio-backend.md#comparator-tests) and
[rule tests](../../runner/structural-rules.md) runner pages and the
[comparator tests contract](../../contracts/comparisons.md#comparator-tests),
which say `check` runs them; the 68 pages that mention `projections check` (16
guides, among them [write an extractor](../../guides/write-an-extractor.md),
[develop a renderer](../../guides/develop-a-renderer.md),
[renderer checks](../../guides/renderer-checks.md),
[comparators](../../guides/comparators.md) and
[structural verification](../../guides/structural-verification.md); the runner
and contract pages; eight built-in renderer pages); the agent skill
([`SKILL.md`](../../../packages/cli/templates/SKILL.md)); and the
[CI setup](../../setup/ci.md).

## Settled questions

The owner settled every question this proposal raised, each as it recommended:

- **Which option?** Option 1: `check` validates; `test` runs every `*.test.yaml`
  and everything that runs code ([decided](#decided)).
- **Where comparator and rule tests run.** Under `test`, since their files say
  "test".
- **What `test` does in CI.** It examines only the checked-out commit, as option
  1's CI rule says.
- **Does plain `projections test --trust` run renderer tests?** Yes, though they
  take minutes: a team asking for tests wants all of them, and
  `test comparators rules extractors` is the faster loop. Revisit if CI times
  say otherwise.
- **Are renderer checks renamed renderer tests?** The kind is `test renderers`,
  and the step and guides say "renderer tests". Each check keeps its ID
  (`opens-fitted`, `--only opens-fitted`), since a test run is made of checks;
  the renderer testing package's API keeps its names until a change of its own.
- **How long does the explicit-choice release last?** One minor release, as
  [0041](../../../.decisions/0041-ci-flag-becomes-remote.md) gave `--ci`. Unlike
  a rename, an unchanged script fails loudly in it rather than passing on less,
  so one release is enough for a team to notice and choose.
- **Do the built-ins' cases move to `test`?** Not yet. Their runner
  ([0065](../../../.decisions/0065-end-to-end-tests-are-data-cases.md)) calls
  `show` and `compare` offline and checks expected failures. The cases stay as
  they are until `test` can express expected failures and comparisons, and are
  then decided with the extractor testing proposal.
- **The extractor testing proposal's first two open questions** (`--tests` on
  `check`, and whether plain `check` runs extractor tests): neither, since
  extractor tests run under `test`
  ([where they land](#where-extractor-tests-land)).
