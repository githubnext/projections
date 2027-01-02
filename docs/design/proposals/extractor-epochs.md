# Epochs: when two extractions can't be compared

Status: proposed. Nothing here is implemented. Its questions are settled
([Settled questions](#settled-questions)), and its decision record is drafted
(below) and waits for approval.

A pull request's base is often extracted by an older extractor than its head
([0203](../../../.decisions/0203-ci-job-projects-own-commit.md)). Usually that
is fine: a later release adds facts, which **fluency** settles (how much of a
schema or vocabulary an extractor understands, a level that rises as facts are
added; see [facts](../../contracts/facts.md#editions)), or fixes a bug, which a
comparison's attribution names. But sometimes an extractor changes how it reads
code so broadly that an old extraction and a new one can't be meaningfully
compared. Comparing them anyway produces a diff full of changes that aren't in
the code, and misses changes that are.

This proposal lets an extractor say so. Each extraction records its extractor's
**epoch**, a plain integer. When the two sides of a comparison come from
different epochs, the Engine doesn't compare them. It reports that they are
incommensurate and which side to extract again. A host that can extract both
sides with one extractor does that instead; one that can't says so plainly,
instead of showing a diff.

The word is packaging's: Debian and RPM put an epoch before a version to mark a
reset across which versions don't compare normally. Here it marks a reset across
which extractions don't compare at all.

**Fluency is today's editions.** The
[facts contract](../../contracts/facts.md#editions) and
[fact editions](fact-editions.md) call a fluency level an _edition_. This
proposal names it fluency: the extraction's `editions` becomes `fluency`, the
fluency level it writes for each schema or vocabulary
(`"fluency": {"api/v0": 4, "api-dotnet/v0": 3}`), and each fact's `since` names
the fluency level that added it. Nothing else about editions changes, and none
of it is implemented yet. A name needs no decision record
([0200](../../../.decisions/0200-what-a-decision-record-is.md)), so the rename
lands in those two pages when this proposal is accepted; until then they keep
the old word.

## Settled decisions this touches

- [0206](../../../.decisions/0206-unknown-rather-than-a-guess.md), _unsure is
  unknown, never a guess_. Fluency is its form for single facts: a fact missing
  on one side is never ambiguous. It covers additive facts within an epoch, and
  this proposal adds the coarser layer above it, for a whole comparison: when
  two readings can't be compared, the comparison says so rather than give a
  confident wrong diff ([0205](../../../.decisions/0205-correctness-first.md)).
  A fact addition never bumps an epoch, and fluency levels are never compared
  across two epochs, because two epochs are never compared.
  [Fact editions](fact-editions.md) rejected "the producer's version with a
  minimum extractor version per fact" because versions don't reach command
  extractors; the epoch isn't a version lookup but a number every extractor
  writes into its own output, the SDKs included, so it reaches them.
- [0203](../../../.decisions/0203-ci-job-projects-own-commit.md), _a CI job
  projects only its own commit_. The Action never re-extracts the base, so in CI
  an incommensurate pair stays incommensurate until the base branch's own CI
  extracts with the new epoch. The Action shows that state; it never checks out
  or extracts the base to fix it.
- [0201](../../../.decisions/0201-extraction-on-owners-compute.md), _extraction
  runs only on the owner's compute_. The Inspector and hosted views can't
  re-extract, so they show the state too.
- [0207](../../../.decisions/0207-one-engine.md), _one Engine_. The rule lives
  in the Engine's existing pairing (`packages/engine/src/pairing.rs`), which
  already refuses to compare extractions of different definitions, and reaches
  JavaScript hosts through `engine.pair`. The producer layer extends the
  Engine's existing attribution (`packages/engine/src/attribution.rs`). Nothing
  here adds a parallel mechanism.
- [0212](../../../.decisions/0212-schemas-evolve-additively.md), _schemas evolve
  additively_. Every schema change is an optional field. The extraction
  envelope, the extraction document and the comparison document are closed
  objects, so readers ship a release before any writer. An epoch is not a schema
  version: it changes what an extractor reads, never what a schema's fields
  mean.
- [0208](../../../.decisions/0208-integrations-in-their-ecosystems-language.md)
  and [0213](../../../.decisions/0213-deprecation-before-1-0.md). Extractors are
  versioned separately, in their own ecosystems, and some aren't ours. A
  comparison across two releases of a bundled extractor shows a diff with a
  notice attributing it to the version change; that stays true. An epoch bump is
  the case where attribution isn't enough, and it is a breaking change, recorded
  in the changelog like any other.
- [0209](../../../.decisions/0209-built-ins-from-public-parts.md), _built-ins
  are made of public parts_. Built-ins declare their epoch the way any SDK
  extractor does, through the SDK's public surface, and a team's pipeline that
  composes a built-in's stages inherits it.
- [0222](../../../.decisions/0222-words-chosen-at-the-edge.md), _words are
  chosen at the edge_. The comparison document holds typed data; hosts, the kit
  and the Action word it from catalogs.

Two contracts hold too. An extractor publishes one document
([extractor result](../../contracts/extractor-result.md)): the epoch and the
producer travel in it, and the runner doesn't rewrite it. And the pull request
comment shows the best of a projection's comparisons in one order
([pull request comments](../../setup/pull-request-comments.md)): an
incommensurate projection is a new status, like `redefined`, and adds no key to
that order, since both artifacts were read and the comparison is complete.

## The case that motivates it

[#1822](https://github.com/githubnext/projections/pull/1822) makes
`typescript-public-api` read a package from its emitted declarations first when
it uses `stripInternal`, rather than from its source. Its author compared the
new reader with v0.14.0 baselines
([comment](https://github.com/githubnext/projections/pull/1822#issuecomment-8230762778)).
Of 188 synthetic inputs, 9 that didn't change compared as breaking across the
two producers, 3 of them with stable IDs. In 33 paired changes checked against
callers, a v0.14.0 baseline missed 7 real losses of a static member; extracting
both sides with the new reader caught all seven.

So neither direction of the old-to-new comparison can be trusted, and no
attribution notice fixes that: "these changes may come from the extractor"
doesn't help a reviewer who was shown false breaks and not shown real ones. We
[replied](https://github.com/githubnext/projections/pull/1822#issuecomment-8242039464)
that we see this as a new major version of the extractor's reading, and
committed to the follow-up this proposal designs: an extraction records its
reading's major version, and comparing two different majors reports that the
base must be re-extracted. That major version is what this proposal calls an
epoch.

## What exists today

- **Extraction documents** (`extraction-document/v0.json`) record, in
  `provenance.extractor`, the extractor's `id`, its identity `version` and,
  since Projections recorded it, the `release` that ran a built-in. The identity
  version is a per-built-in integer (`IDENTITY_VERSIONS` in
  `packages/extractors/catalog/src/lib.rs`) that changes when an extractor
  writes IDs differently; a command extractor's is `unversioned`, and it has no
  `release`.
- **Pairing** (`packages/engine/src/pairing.rs`) decides whether two extractions
  can be compared: same projection, same definition, same declared sources. The
  CLI's `pairing_mismatch` turns a refusal into an error, `projections compare`
  exits 1, and the host's `computeComparison` throws `ComparisonError`
  (`definition-mismatch`). No comparison document is written.
- **Attribution** (`packages/engine/src/attribution.rs`,
  `packages/host/core/src/attribution.ts`) compares the sides' configuration
  files, identity version and release, and leads the view with a notice such as
  "A different Projections release extracted each side (0.14.0 → 0.15.0)". It
  never refuses.
- **The Action** detects a definition mismatch by matching the CLI's error text
  (`redefined` in `pull-request/lib.mjs`), shows the head alone, and labels the
  projection "definition changed".
- **Renderers** receive the extractions, the comparison, its review and the
  presentation environment (`packages/renderers/sdk/src/protocol/messages.ts`),
  but no provenance.
- **Fluency** (the facts contract's editions) is decided but not implemented.

## Proposal

Each extraction records three things about what read it. Only the first two are
a contract.

| Layer    | What it is                                           | Compared                            | When the sides differ                                 |
| -------- | ---------------------------------------------------- | ----------------------------------- | ----------------------------------------------------- |
| Epoch    | A plain integer per extractor                        | For equality only                   | Not compared: incommensurate, with the side to redo   |
| Fluency  | `fluency` and `unrecorded`, per schema or vocabulary | Fact by fact, within an epoch       | Unknown facts are `unrecorded` or recovered           |
| Producer | The extractor's name and version                     | Never as a contract; only to report | Compared as usual, with a notice naming both versions |

This isn't semver for extractors. Bumping an epoch is a deliberate, recorded
statement that extractions from either side of it can't be compared. Everything
below it is either an addition, which fluency handles, or a fix, which the
producer layer names so a reader knows a fix may explain a difference.

### 1. The epoch

An extraction's envelope (`extraction/v0.json`) gets an optional `epoch`, a
positive integer:

```json
{
  "protocolVersion": 0,
  "schema": "api/v0",
  "epoch": 2,
  "entities": [],
  "relationships": []
}
```

**Absent means 1.** Every extraction written before this proposal, by any
extractor, reads as epoch 1, and writers leave `epoch` out while it is 1. So no
existing extraction or digest changes, and only an extractor that has
deliberately bumped writes the field. `epoch` is part of the extraction and so
of its digest: the same code read in two epochs gives two different extractions.

**Where it's declared.**

- **SDK extractors.** The extractor declares it once, where it builds its
  result: `epoch` is an extraction field, so `result({epoch: 2, …})` in
  TypeScript, and each SDK's equivalent. An extractor library that exports a
  default pipeline exports its epoch beside it (for example `EPOCH` in
  `@githubnext/projections-sdk/extractors/typescript-public-api`), and its
  default composition writes it, so a team that composes the library's stages
  inherits it without knowing it exists.
- **Built-ins.** The same way, through the same public part: a built-in's
  library declares its epoch, its default composition writes it, and a comment
  beside the constant names the pull request that last raised it, as
  `IDENTITY_VERSIONS` does today. A Rust built-in writes it where it builds its
  extraction.
- **Command extractors without an SDK.** They write `epoch` in their output, or
  leave it out and stay at 1.
- **A team's own pipeline.** Code in the repository that the definition declares
  as sources is already covered: changing it changes the definition digest, and
  pairing refuses the pair as `components`. So a team doesn't bump an epoch for
  its own stages; the epoch is for extractor code that lives outside the
  repository, in the CLI or in a package from a registry.

**When to bump.** An extractor bumps its epoch when, for a broad class of
inputs, comparing an old extraction with a new one would show changes that
aren't in the code or miss changes that are, so that a diff across the bump
misleads more than it informs. A new fact never bumps it; fluency covers it. A
bug fix that changes output for a narrow class of inputs doesn't either; the
producer layer names it. A bump is a breaking change: the pull request has a
changelog fragment that says what changed in how it reads code and that
comparisons across it need both sides extracted with the new extractor.

### 2. One rule, in pairing

`pairing` gets one more outcome, checked after the projection, definition and
declared sources agree, since only then are both sides the same extractor:

```rust
/// The sides were read by different epochs of their extractor.
Epoch { before: u64, after: u64 },
```

Each side's epoch is its `extraction.epoch`, or 1 when absent. An extractor's
epoch only ever increases: a bump raises it, and a release never writes a lower
epoch than an earlier release of the same extractor did. So the lower of two
epochs is the older reading, and that order is used for one thing only, to pick
the side to extract again. Epochs are compared only for equality: 1 against 2
and 3 against 2 are equally incommensurate, and nothing is ordered beyond naming
which side to extract again. An absent epoch against a present one is 1 against
that value, so an old extraction is never placed by its release, as alternative
E of [fact editions](fact-editions.md) also rejected for fluency levels.

Because the epoch is in the extraction itself, not only in the document's
provenance, the same check guards the entry points that compare raw extractions
without pairing them. Those entry points take two bare extractions, which carry
no extractor ID, so they keep the precondition they already have: their caller
passes two extractions of one definition, and so of one extractor (the CLI's
`--before-extraction` and `--after-extraction` with `-p` or the definition the
documents name; the fixture workbench with one projection). Under that
precondition, the Engine's `compare` and the comparator runtime refuse two
extractions whose epochs differ, and the host's `compareExtractions` (which the
Inspector's fixture workbench uses) reports them as incommensurate rather than
calling either. So change detection, the comparators and integrity never see an
incommensurate pair, whichever way a caller reaches them. Attribution still runs
on a pair of documents, so a host can say who read each side.

### 3. The incommensurate comparison

Today a refused pair produces no comparison document. An incommensurate pair is
a result worth saving and showing, so the comparison document
(`comparison-document/v0.json`) gets an optional `incommensurate`. A document is
one or the other, never both: with `incommensurate`, it has no `comparison` or
`comparator`; without it, both are required, as today:

```json
{
  "format": "projections.comparison",
  "version": 0,
  "before": {"…": "the base's extraction document"},
  "after": {"…": "the head's extraction document"},
  "incommensurate": {
    "part": "epoch",
    "extractor": "typescript-public-api",
    "before": 1,
    "after": 2,
    "reextract": "before"
  },
  "attribution": {
    "status": "differs",
    "differences": [{"part": "release", "before": "0.14.0", "after": "0.15.0"}],
    "unrecorded": []
  }
}
```

- `part` is `epoch`, the one reason this proposal adds. The shape leaves room
  for others; a definition mismatch is handled separately (see the settled
  questions).
- `extractor` is `provenance.extractor.id`, the same on both sides.
- `before` and `after` are the two epochs.
- `reextract` names the side to extract again with the other side's extractor:
  the side with the lower epoch, the older reading, since epochs only increase
  (section 2). That's the base in a pull request that upgrades its extractor.

The document still holds both extraction documents, so a host can show either
side on its own.

**The remedy, as viewers read it** (`hostMessages`, English shown):

> Not compared. The base and head were read by different epochs of
> `typescript-public-api` (1 and 2), which read code too differently to compare:
> a diff between them would show changes that aren't in the code. Showing the
> head alone. To compare them, extract the base again with the head's extractor.

The sides in the last sentence come from `reextract`: when it names `after`, the
message says to extract the head again with the base's extractor.

When the producers are known, the message names them: "read by
`typescript-public-api` in Projections 0.14.0 (epoch 1) and 0.15.0 (epoch 2)".

**The CLI.** `projections compare` prints, for that projection:

```text
typescript-public-api-surface: not compared. The base was read with epoch 1 of
typescript-public-api (Projections 0.14.0) and the head with epoch 2
(Projections 0.15.0), which can't be compared. Extract the base again with the
head's extractor; `projections compare <base>..<head>` does when this machine
can extract both.
```

As in the viewers' message, which side to extract again follows `reextract`.

It exits with a new status, **3, "not compared"**, distinct from 0 (compared)
and 1 (failed), so a script never mistakes it for an empty diff or a crash.
`--json` and `--output` still write the document. With `--all`, the status is 1
when any projection failed, else 3 when any wasn't compared, else 0.
`projections show --from` presents a saved incommensurate document the way the
Inspector does.

### 4. Hosts that can extract both sides

A host re-extracts only where it already runs extractors, only with the
extractor it already runs, and only when the pair it has is incommensurate. It
first pairs what it has, reused or not: two stored extractions that share an
epoch compare as they are, whatever epoch this CLI's own extractor writes. So a
CLI that writes epoch 2 still compares two epoch 1 artifacts of revisions it
can't extract (an artifact-only range, `--workspace none`).

- **`projections compare <base>..<head>` with a built-in.** When both sides were
  extracted here, the CLI was the extractor for both, applying one definition,
  so they share its epoch by construction; the persistent cache is keyed by the
  CLI's version, so it never mixes epochs either. A pair can differ only when
  the CLI reused a CI artifact (`--remote`, `--artifact`) for one side or both.
  Then it extracts again, itself, each reused side whose epoch isn't the one its
  built-in writes and whose revision it can extract here, with a note that it
  did, and pairs again. When a side it would have to extract again isn't
  available here, it reports the pair as incommensurate.
- **`projections compare` with a command extractor.** Its epoch is known only
  after it runs, and the persistent cache can't tell two installations of it
  apart: its key names the CLI's build and the extractor's identity version
  (`unversioned` for a command), never the extractor's own version
  (`packages/cli/src/runtime/cache_key.rs`), so a cached side can hold an epoch
  the installed extractor no longer writes. When the pair differs and either
  side was reused, from a CI artifact or from the cache, one side or both, the
  CLI extracts each reused side here again, if it can, bypassing both, and pairs
  again. When both sides were then extracted here and still differ, each
  revision ran its own installed version of the extractor (a pull request that
  upgrades the package, say), and the CLI reports the pair as incommensurate
  rather than run one revision's installed packages on the other's files. Its
  message names the opt-in route that does exactly that, where it applies:
  `--hold-extractor` already runs the working tree's installed Node packages,
  and the extractor they hold, over each commit's files, passing over the cache
  and CI's extractions, so both sides share one epoch. Its extractions are
  `approximate` and say so, and it holds only Node packages today, not what
  other ecosystems' prepare steps install
  ([holding the extractor fixed](../../runner/network.md#holding-the-extractor-fixed)).
- **`serve`, `view`, VS Code and the Copilot canvas** get comparisons from the
  CLI, so they re-extract when it does and show its incommensurate result when
  it doesn't.
- **History sweeps** follow the same rule for each pair they reuse.

Hosts that can't extract show the result:

- **The Action** reads `incommensurate` from the document, not from the CLI's
  text. It checks for exit status 3 with a written document before its generic
  error path, which today treats any nonzero status as a failed comparison
  ([`render.mjs`](../../../packages/integrations/github-action/src/pull-request/render.mjs)),
  so a not-compared projection is never reported as an error. The projection
  gets the status `incommensurate`, labelled "not compared: the extractor's
  epoch changed" in the comment's table, and is drawn from the head alone, as
  `redefined` projections are, with the remedy as its lead. The Action compares
  one exact pair: the pull request run's artifact and the artifact of the base
  branch commit its merge commit merges into. An epoch mismatch doesn't by
  itself show that the pull request upgraded anything: the Action's `version`
  input can float (`latest`, or a major such as `v0`), so an unchanged workflow
  installs a newer release than the base commit's run did. So the remedy depends
  on how the CLI was installed, on which extractor wrote the epoch, and on
  `reextract`. A floating version can change only what the CLI provides: a
  built-in, whose extraction records the CLI's `release`. A package extractor
  that the commit's lockfile pins writes the same epoch when its run is run
  again. A command extractor installed some other way (a program on `PATH` that
  CI installs) may or may not float, and the Action can't tell which. For the
  CLI itself, the Action knows only how this run installed it, its own `version`
  input: an artifact records the release that ran, not whether it was asked for
  exactly or as `latest`, so how the base commit's run installed it is unknown.
  The Action picks the remedy by its own input, and a remedy that depends on the
  base's run says so:
  - **A floating version, a built-in whose releases differ.** The side
    `reextract` names was extracted by an older release than the other. Its own
    CI run, run again, installs the current release and writes the current
    release's epoch. That makes the pair comparable only when the current
    release writes the other side's epoch; when it writes a newer one still,
    both commits' runs need running again. So the remedy says: "It compares once
    both sides are read with the same epoch: run the base commit's Projections
    run again, and this pull request's too if the current release is newer than
    both", and, since the base's run may have pinned its release, "If the base
    commit's run installs a fixed release, running it again doesn't change its
    epoch, and pull requests that run after this one merges compare as usual"
    (with the sides swapped when `reextract` is `after`). Each run projects only
    its own commit, as 0203 requires.
  - **A command extractor whose installation the Action can't see.** The remedy
    is conditional: "If this extractor is installed at a floating version in CI,
    running both commits' Projections runs again may make them comparable; if
    it's pinned, see below."
  - **A pinned version, or an extractor the commit's lockfile pins, `reextract`
    is `before`** (the pull request upgrades Projections or an extractor
    package): "This pull request changes how the extractor reads code, so CI
    can't compare it with its base. Pull requests that run after it merges
    compare as usual." The base gets the new epoch only when the upgrade reaches
    the base branch, which for this pull request means never.
  - **A pinned version, or an extractor the commit's lockfile pins, `reextract`
    is `after`** (the pull request pins an older extractor than its base): "It
    compares once this pull request extracts with the base's extractor."

  It also offers a local comparison when one extractor on a reader's machine can
  read both revisions: `projections compare <base>..<head>` for a built-in,
  which the CLI is, and `projections compare --hold-extractor <base>..<head>`
  for a command extractor whose extractor is a Node package (see section 4).

- **The Inspector** and other browser hosts get the result from `engine.pair`
  (or a saved document) and show a "Not compared" state, not an error: the
  remedy, who read each side, and a choice of which side to view on its own.
  `computeComparison` returns it as a result rather than throwing
  `ComparisonError`.

### 5. The producer

An extraction's envelope also gets an optional `producer`, what the extractor
says it is:

```json
"producer": {"name": "@acme/projections-drizzle", "version": "0.15.0"}
```

The SDKs write it from what the extractor declares, which it can read from its
own package manifest. Built-ins don't write it: their name is
`provenance.extractor.id` and their version `provenance.extractor.release`,
which the runner already records. `producer` is informational: no rule reads it,
and it never decides whether or how two extractions compare.

Attribution's `Producer` gains the name and version, from `producer` or, for a
built-in, from provenance. Its existing `release` difference stays for
built-ins, and a new `producer` difference covers extractions that record
`producer`. Names are the extractor's own declaration, which pairing doesn't
check, so one command definition can report two names; each side keeps its name
and version together, and the difference is reported when both sides record a
producer and either field differs. When only one side records one, the producer
is unrecorded, not a difference: an extractor can start recording it without
changing, and attribution already treats what one side doesn't record as unknown
(`packages/engine/src/attribution.rs`):

```json
{
  "part": "producer",
  "before": {"name": "@acme/projections-drizzle", "version": "0.14.0"},
  "after": {"name": "@acme/projections-drizzle", "version": "0.15.0"}
}
```

The lead notice then reads "The base was read by `@acme/projections-drizzle`
0.14.0 and the head by 0.15.0: these changes may come from the extractor rather
than from the code", so a reader knows a bug fix may explain a difference. When
the names differ, it names both. `attribution.differences` holds at most one
entry per part, so its `maxItems` grows from 3 to 4.

### 6. Provenance in the renderer protocol

The host already leads the view with the attribution notice, so most renderers
need nothing. A renderer that labels a side itself, such as the `api` renderer's
"not recorded in the base" from fluency, can name who read it. The comparison
`InitPayload` gets an optional `producers`:

```ts
producers?: {before: RendererProducer; after: RendererProducer}

interface RendererProducer {
  /** `provenance.extractor.id`. */
  extractor: string
  /** The producer's name and version, when the extraction records them. */
  name?: string
  version?: string
  /** The extraction's epoch. */
  epoch: number
}
```

The kit adds `producerDifference(payload)`, which returns a structured message
from `kitMessages` ("base read by `drizzle-schema` 0.14.0, head by 0.15.0") when
the sides differ and nothing when they don't, so no renderer words it itself. In
the two-pane modes, where the host labels each pane, the host adds the same
words under each pane's label. A renderer never sees an incommensurate pair:
hosts draw one side alone, as an extraction.

## Migration

- **Every existing extraction is epoch 1.** Nothing is rewritten, no digest
  changes, and no comparison between two existing extractions changes.
- **Readers first.** Release N's Engine, CLI, Action, hosts and schemas accept
  `epoch`, `producer` and `incommensurate`. Nothing writes them yet. An older
  CLI that meets a newer extraction rejects it as it rejects any unknown field,
  so users upgrade before they meet one.
- **Writers next.** Release N+1's SDKs write `producer`, and `epoch` when an
  extractor declares one other than 1.
- **First use.** `typescript-public-api`'s declaration-first reader (#1822)
  lands with epoch 2, in a release at or after N+1, with a changelog fragment
  under breaking changes. The pull request that upgrades a repository's
  Projections to that release shows its `typescript-public-api` projections as
  not compared, since its base was read with epoch 1. Pull requests whose last
  run merged into an older base keep comparing epoch 1 with epoch 1, and those
  that run after the upgrade merges compare epoch 2 with epoch 2. A repository
  whose Action floats to the latest release gets the new epoch without such a
  pull request: its pull requests that run on the new release show as not
  compared until both sides are read with one epoch, when their base commit's
  run is run again on a release that writes the head's epoch (both runs, if a
  newer epoch has shipped since) or the base branch moves on. That one-time cost
  is the point: those comparisons would have been wrong.

## Alternatives

**A. Package semver as the contract (major incommensurate, minor additions,
patch fixes).** An extractor's package version describes its library API, not
how it reads code: a breaking SDK change can leave output identical, and a patch
can change output. Third-party and command extractors version themselves however
they like, and in-repository extractors have no version at all.

**B. Always compare, with an attribution notice.** That's today's behavior for a
release difference. For an epoch change it puts a confident diff with false
breaks and missed losses in front of a reviewer, under a notice that can't say
which changes to discount.

**C. A minimum producer version per extractor.** The rule would need each
ecosystem's version ordering and would place every unversioned extraction by
guesswork; [fact editions](fact-editions.md) rejected the same for facts.

**D. Re-extract the base in CI.** It breaks 0203: the job didn't build or set up
the base, so its extraction could be wrong or fail for unrelated reasons.

**E. Fold the epoch into the identity version.** Identity versions already
exist, but only for built-ins (command extractors are `unversioned`), they live
in provenance rather than in the extractor's own output, and an ID change is
bridgeable: `previousIds` and correspondence can match items across it, and the
comparison names it. An epoch change isn't bridgeable.

**F. An epoch per run rather than per extractor**, so declaration-first could
stamp 2 only for packages with `stripInternal`. It's finer, but an epoch would
then depend on the input, and two runs of one release could disagree. One
integer per extractor costs one re-extraction and stays easy to reason about.

**Chosen:** an epoch per extractor, compared for equality in pairing, with
fluency beneath it and the producer recorded for attribution only.

## Contract and schema shape

- `extraction/v0.json`: optional `epoch` (integer, minimum 1; absent means 1;
  part of the digest) and `producer` (`{name, version}`, both non-empty strings;
  part of the digest, like everything in the extraction).
- `comparison-document/v0.json`: optional `incommensurate`
  (`{part: "epoch", extractor, before, after, reextract}`), exclusive with
  `comparison` and `comparator` (a `oneOf`: either `incommensurate` and neither
  of them, or both of them and no `incommensurate`), so a saved document is
  either a comparison or not compared, never both; attribution's `difference`
  gains a `producer` part (`{part, before, after}`, each side `{name, version}`,
  reported only when both sides record one), and `differences.maxItems`
  becomes 4.
- The Engine: `Pairing::Epoch`, through `engine.pair` as
  `{"pairing": "epoch", "before": 1, "after": 2}`; attribution's `producer`
  difference.
- The CLI: exit status 3 for "not compared", documented in the reference.
- The renderer protocol: optional `producers` on the comparison payload; the
  kit's `producerDifference`.
- The facts contract: `editions` is named `fluency`, an object from each schema
  or vocabulary ID to its fluency level, and each fact's `since` names a fluency
  level.
- The SDKs: `epoch` and `producer` as extraction fields, with a conformance
  case; each extractor library that bumps exports its epoch.

## Settled questions

1. **The name for editions.** Fluency. The field is `fluency`
   (`{"api/v0": 4, "api-dotnet/v0": 3}`), and each fact's `since` names the
   fluency level that added it. It versions domain schemas as well as
   vocabularies, and it doesn't read as one more vocabulary ID beside the
   extraction's `vocabularies`.
2. **The CLI's exit status.** 3, "not compared", with the document still
   written, so scripts can't mistake it for "no changes" or a crash.
3. **Holding the extractor fixed locally.** Not automatically: an `approximate`
   extraction stays a choice the person makes. The remedy names
   `--hold-extractor` where it applies.
4. **Where `producer` lives.** In the extraction: it's the extractor's own
   statement, and the runner doesn't rewrite output. A different producer making
   a different digest is honest. It isn't the persistent cache's producer (the
   CLI's build and the extractor's identity version), which this proposal leaves
   as it is; section 4 says when a re-extraction bypasses that cache.
5. **Guarding the bump.** `tools changelog` fails when a built-in's epoch
   changes without a changelog fragment, since a silent bump turns every
   comparison across it into "not compared" for users who weren't told why. The
   guard moves with the built-ins when they leave this repository.

Whether a definition mismatch should use the same document is left out: the
Action's matching of the CLI's error text to find `redefined` projections is
being removed separately, with all such matching in the repository.

## Draft decision record

Not yet in `.decisions/`; it lands once approved. Fluency needs no record of its
own: it's a name, and a name lives in the docs beside what it names.

> **Two epochs of an extractor are never compared**
>
> **Decision.** Each extraction records its extractor's epoch, an integer the
> extractor raises when it starts reading code too differently for its old and
> new output to be compared. Projections never compares two extractions from
> different epochs: it reports them incommensurate and names the side to extract
> again.
>
> **Why.** A diff across such a change shows changes that aren't in the code and
> misses ones that are: declaration-first `typescript-public-api` (#1822)
> compared 9 of 188 unchanged inputs as breaking and missed 7 real losses in 33
> paired changes. A notice can't say which changes to discount
> ([0206](../../../.decisions/0206-unknown-rather-than-a-guess.md)).
>
> **Implications.**
>
> - Raising an epoch is a breaking change, recorded in the changelog. A new fact
>   never raises it: fluency covers that.
> - Epochs only increase, so the side with the lower one is extracted again.
>
> **Rejected alternatives.**
>
> - Comparing with a notice: it shows a confident wrong diff.
> - Package semver: a version describes a package's API, not how it reads code.
