# Fact editions: a fact missing on one side is never ambiguous

Status: proposed, for design review. Nothing here is implemented. Draft decision
[0071](../../../.decisions/0071-fact-editions.md).

A pull request's base is often extracted by an older release than its head, and
one CLI compares both files. When a fact (a field of an item's `data`) is
missing on one side, today's extraction can't say why. Either its value is the
default, which the extractor leaves out, or the extractor that wrote it didn't
know the fact yet. Every new fact settles this by hand, fact by fact, in the
Engine, the comparator rules and the docs, and contributors keep getting it
wrong in one direction or the other.

This proposal makes the schema say what each fact's default is, and makes each
extraction say which facts its extractor knows. With both, one rule in the
Engine settles every fact the same way.

## Settled decisions this touches

- [0043](../../../.decisions/0043-public-api-fidelity.md), _a public API change
  is never silently invisible_. It made `contract.printed` the one fact whose
  one-sided presence is no change, "only `printed`", and set the readers-first
  rollout. This proposal generalizes that exception into a declaration any fact
  can make, and keeps readers first. When accepted, its record supersedes the
  "Only `printed`" implication of 0043 and nothing else.
- [0012](../../../.decisions/0012-additive-schemas.md), _additive schemas_.
  Everything here is additive within `v0`: an optional envelope field, and
  annotations on existing properties. An edition only grows, and a fact is never
  removed from one.
- [0003](../../../.decisions/0003-ci-job-projects-own-commit.md), _a CI job
  projects only its own commit_. It is why the base and head come from different
  releases: the base's artifact was made by whatever release its own CI ran, and
  the consumer never re-extracts it. This proposal makes those artifacts
  comparable as they are, rather than asking anyone to re-extract.
- [0004](../../../.decisions/0004-one-engine.md), _one Engine_. The rule lives
  in the Rust Engine (change detection and integrity) and in the comparator
  runtime that feeds the rules, never in JavaScript.
- [0009](../../../.decisions/0009-public-sdks-for-first-party.md) and
  [0021](../../../.decisions/0021-built-ins-from-public-parts.md). The SDKs
  write the edition for every extractor, first-party or not, from a public
  constant generated from the schema.
- [0018](../../../.decisions/0018-integrations-as-extractors.md),
  [0048](../../../.decisions/0048-deprecation-optional-before-1-0.md) and
  [0045](../../../.decisions/0045-extractions-combine-within-one-extractor.md).
  Extractors are versioned separately, in five ecosystems, and some aren't ours.
  So what an extraction knows has to be stated in the extraction, not looked up
  from a table of our releases.
- [0019](../../../.decisions/0019-extractors-are-stage-pipelines.md),
  _extractors are stage pipelines_. A team can drop a stage, so one release can
  leave out a fact another run of the same release records. The extraction has
  to be able to say so.
- [0017](../../../.decisions/0017-correctness-over-zero-setup.md) and
  [0011](../../../.decisions/0011-debt-only-steps-down.md). An honest `unknown`
  beats a confident wrong answer, and the upgrade test's known failures only
  shrink.

The [subject presence](subject-presence.md) proposal made the same move at the
envelope level: `presence` omitted means "not reported, which is unknown", never
"absent". This proposal does it for facts.

## The problem, in three pull requests from one week

All three add a `.NET` fact under `contract.native`, which `api/v0` doesn't
type. Each extractor documents its native facts in prose, and
`api-compatibility` reads them with `nativeFact(d, key)`, which returns null for
both "absent" and "unknown".

- [#1821](https://github.com/githubnext/projections/pull/1821) adds
  `native.placed`, where each generic parameter a member names sits. With an
  older base, every generic member would read as changed, so it adds the path to
  the Engine's one-sided allowlist, `ONE_SIDED`, beside `printed`.
- [#1828](https://github.com/githubnext/projections/pull/1828) adds
  `native.fieldRefKind`. An unchanged `public struct S { public int F; }` from a
  base extracted on `main` compares as `unknown`, because the base has no
  `fieldRefKind` and the head records `value`. And `int F` → `ref int F` against
  an old base is `unknown`, which is correct (the old extractor couldn't see
  `ref`), but only by accident of the rule's wording.
- [#1830](https://github.com/githubnext/projections/pull/1830) adds
  `native.refLike`, written even when false, so `refLike: false` against a
  missing `refLike` is a change. Its body says so: "One missing fact yields
  `unknown`, even for an otherwise unchanged struct."

Each pull request reasoned about mixed-version comparisons on its own, and each
reached a different answer. All three are correct within their own fact; the
cost is that nobody can tell from the schema which answer a fact gets.

## Where one-sided handling lives today

**Engine.** `packages/engine/src/volatility/assess.rs` has
`ONE_SIDED: &[&[&str]] = &[&["contract", "printed"]]`. `one_sided` adds a listed
path to the skip set when exactly one side has it. `assess` (change detection)
and `same_content` (the integrity check that stops a comparator from hiding an
unchanged item, `packages/engine/src/comparison/integrity.rs`) both apply it.
Every other path compares strictly: absent and present differ. The Engine's
typed `api/v0` record (`packages/engine/src/data_rules/api.rs`) knows each
contract fact's type but no defaults, and rejects an unknown contract field. So
today's readers must learn a fact before any writer writes it.

**Comparators.**

- `api-compatibility.comparator.yaml`, `facts(d)`: "Absent booleans are false".
  This is a default convention in the rules, matching the schema's prose.
- `printedChanged`: "both sides have it and it differs"; `modified` also removes
  `printed` from `changedFacts`. This is the comparator half of `ONE_SIDED`.
- `unrecordedTypeParameters`: when one side has no `typeParameters` but its
  signature's header writes `<…>`, the extraction predates the fact. This is a
  heuristic reading of an old extraction's text, specific to one fact.
- `nativeFact(d, key)` and `nativeText`: null for absent. Each native rule
  decides what null means.
- The default comparator (`packages/comparators/default`), and the
  `agentic-workflows` and `runtime-policy` rule files, have no one-sided
  handling: any added or removed field is a change.

**Schemas.** `api/v0.json`'s `contract` says "Booleans that are absent are
false". Its `printed` description carries the one-sided rule in prose. `native`
is open: "Each public API extractor documents its own." The extraction envelope
(`extraction/v0.json`) has `protocolVersion: 0` and the domain `schema`
(`api/v0`); no field says which facts the extractor knows. The saved document's
`provenance.extractor` has `version` and `release`, but raw extractor output
doesn't, and neither maps to facts.

**Docs.** `docs/design/public-api-fidelity.md` ("Text on one side only") states
the `printed` rule and that "other facts, such as `readonly`, which is left out
when false, must still count when they appear or disappear".

**Other domain schemas.** `database/v0`'s `namespace` is "null or absent when
the item is in the default one, or it's unknown": two meanings in one absence.
That one is ambiguous within a single version; editions would let it split the
meanings later. `architecture/v0`, `graph/v0`, `metrics/v0`, `treemap/v0` and
`dag/v0` keep most data open, and their typed vocabularies
(`packages/schemas/schemas/vocabularies/*`) have grown fields over time without
a one-sided rule. A field the default comparator reads shows as a modification
the first time a base from before it is compared. `api/v0` is where it hurts
today, because `api-compatibility` turns facts into verdicts (`breaking`,
`unknown`) that reviewers act on. The design is the same for every schema, and
`api/v0` adopts it first.

**Evidence from the upgrade test.** The upgrade test
([#1848](https://github.com/githubnext/projections/pull/1848)) extracts every
built-in's fixtures with v0.12.0 and with `main`, then compares them with
`main`. Today `main` is consistent with v0.12.0: 84 checks, one known failure,
which is an ID scheme change (`workspace-dependencies`), not a fact. The
one-sided breaks are in the open pull requests, which is where the test now
catches them: a new fact without a declaration would fail an identity check with
`data.contract.native.refLike: absent → false`.

## Proposal

### 1. The schema declares each fact

Every optional fact in a domain schema or vocabulary declares how it compares
when one side doesn't have it. There are two kinds:

- **With a default**: absent means this value. Extractors omit it, and
  comparison reads an absent fact as its default on both sides. So
  `refLike: false` and no `refLike` are the same. `readonly: false`,
  `static: false`, `fieldRefKind: "value"` and `refLike: false` are this kind.
- **Without a default**: absent means "not recorded for this item", never a
  value, so one side's absence says nothing. `printed` (emit can fail for one
  declaration) and `placed` (derived from names the extraction already holds)
  are this kind. This is today's `ONE_SIDED`, declared where the fact is.

Each fact also declares the **edition** that introduced it (below). In JSON
Schema, `default` is a standard annotation; the kind and edition are two
annotations of our own on the property, for example:

```json
"refLike": {
  "type": "boolean",
  "default": false,
  "x-projections": {"since": 3},
  "description": "…"
}
```

Native facts get typed homes: one vocabulary per ecosystem over `api/v0`
(`api-dotnet/v0`, `api-typescript/v0`, …), using the existing `vocabularies`
mechanism, which already types an extraction's `data` per kind and is checked by
the Engine. The extractors' READMEs and the compatibility models document 28
native facts today, typed nowhere; each moves into its ecosystem's vocabulary
with its type and default.

### 2. Each extraction declares its editions

An **edition** is a number per schema and per vocabulary: the count of fact
additions so far. Adding a fact appends it at the next edition; nothing else
changes an edition. An extraction declares the edition its extractor writes for
each schema and vocabulary it follows, plus any facts of those editions that
this run didn't record (a dropped stage, decision 0019):

```json
{
  "protocolVersion": 0,
  "schema": "api/v0",
  "vocabularies": ["api-dotnet/v0"],
  "editions": {"api/v0": 4, "api-dotnet/v0": 3},
  "unrecorded": ["contract.printed"]
}
```

A fact is **known** to a side when its edition is at most that side's edition
for its schema or vocabulary, and it isn't `unrecorded`. Extractors written with
the SDKs get the edition from a constant generated from the schema
(tools/sdkgen, as the SDKs' other schema constants), so a team never types it. A
stage that writes a fact registers it, so dropping the stage lists the fact in
`unrecorded`.

### 3. One rule, in the Engine

For each declared fact of each item pair:

| Known to   | Values                                      | Result                                                           |
| ---------- | ------------------------------------------- | ---------------------------------------------------------------- |
| Both sides | compared with absent read as its default    | a change exactly when they differ                                |
| One side   | that side's value is the default, or absent | no change                                                        |
| One side   | a non-default value                         | `modified`, with the fact listed as unrecorded on the other side |
| Neither    | —                                           | ignored                                                          |

A fact without a default is never a change when only one side has a value,
whatever the editions say.

The Engine reports a one-sided non-default value on the change itself, as
`unrecorded: [{path, side}]`, beside `varied`. So every comparator and renderer
can see it, and the integrity check accepts `modified` for it. The comparator
runtime normalizes declarations before rules run: known absent facts become
their defaults, and unknown ones are removed. So `facts(d)` no longer needs
"absent booleans are false", and `nativeFact` no longer conflates absent with
unknown. Rules also get one primitive, `unrecorded(change)`, the paths above.
`api-compatibility` adds one rule: a change whose only differences are
unrecorded facts is `unknown`, rule `unrecorded`. The message reads like "The
base's extractor (api-dotnet edition 2) didn't record `native.refLike`, which
the head records as `true`; re-extract the base to classify it". Facts the rules
do classify still classify as before; `unknown` applies to that declaration
alone.

An extraction whose edition is newer than the reader's is refused with a clear
message ("api/v0 edition 6; this CLI knows edition 4: update Projections"). This
replaces today's "unknown contract field". Readers still come first.

### 4. The upgrade test stays as the guardrail

The upgrade test ([#1848](https://github.com/githubnext/projections/pull/1848))
compares the pinned release's extractions of every built-in fixture with this
checkout's. A fact that lands without a declaration shows up there as an
identity failure naming the path (`absent → …`), before any user sees it.

## Alternatives

**A. The status quo: an allowlist plus per-rule handling.** It works when each
author remembers, and three didn't in a week. It also hides changes: a path in
`ONE_SIDED` is skipped whenever one side lacks it, so if the head's value is one
the base's extractor couldn't have seen, the change is silently nothing. 0043
forbids exactly that. And the allowlist lives in the Engine, so third-party
extractors can't add their facts to it.

**B. Defaults alone, with no editions.** The schema declares defaults, and an
absent fact always means its default. This fixes #1830's `false` against missing
and #1828's unchanged struct. But it gives **false breaks** when an old
extractor couldn't see a non-default value. Take an unchanged `ref int F` with a
base extracted before `fieldRefKind`: the base reads as the default `value`, the
head records `ref`, and the comparator reports `value → ref`, CP0002, on an API
nobody changed. A false `breaking` is worse than an honest `unknown`: reviewers
learn to ignore the label (0017). Defaults are half of the answer; editions are
the other half.

**C. The producer's version, plus a per-fact `since` version.** The saved
document's `provenance.extractor.version` (or `release`) is compared with
`since` on each fact. It needs no new envelope field. But raw extractor output
has no provenance, and saved documents from command extractors have no release.
Extractors are versioned per ecosystem (0018, 0048), and some are third-party,
so `since` would need a version per extractor ID, kept in the schema or the
Engine for extractors we don't own. And it can't express a dropped stage. It
would be workable for our bundled built-ins alone.

**D. The full set of recorded facts in each extraction.** For example
`"facts": ["contract.readonly", "contract.native.refLike", …]`. It is exact, it
handles dropped stages, and it assumes no ordering. It costs a list of paths in
every extraction (dozens for `api/v0` with a vocabulary), and an extractor's
list can drift from what it writes unless the SDK derives the list from the
stages that ran. It is the fallback if reviewers prefer explicitness. Editions
plus `unrecorded` say the same thing compactly, because facts are only ever
appended (0012).

**Recommendation:** editions plus `unrecorded` (this proposal), with defaults
and the no-default kind declared in the schema.

## Contract and schema shape

- `extraction/v0.json`: two optional envelope fields, `editions` (an object from
  schema or vocabulary ID to a positive integer) and `unrecorded` (unique fact
  paths, each a dotted path under `data`). Both are part of the digest. Since
  the envelope has `additionalProperties: false`, readers must ship first.
- Domain schemas and vocabularies: `default` and `x-projections.since` on each
  optional fact, and an `x-projections.edition` at the top (the highest
  `since`). If the generated reference docs and the schema linter need it, an
  annotation vocabulary is declared for `x-projections`. Whether the annotation
  is `x-projections` or a `$defs` table of facts is open (question 3).
- The comparison schema: `unrecorded` on a change, optional, present exactly
  when a fact differs because one side didn't know it.
- The comparator rule language: normalized declarations, and the
  `unrecorded(change)` function. Nothing else; rules stop handling absence.

## Rollout

1. **Readers.** The Engine and the comparator runtime accept `editions` and
   `unrecorded`, read schema defaults, normalize, and report `unrecorded`.
   `api/v0` and the new ecosystem vocabularies declare every current fact with
   its default or no-default kind. The current set is **edition 1**. Nothing
   writes `editions` yet.
2. **Old extractions.** An extraction without `editions` is read as edition 1:
   the facts of the last release before this lands. Extractions from older
   releases may lack facts from before edition 1, such as `printed` and
   `typeParameters`. For those, `printed` is no-default anyway, and the
   `unrecordedTypeParameters` heuristic stays until such artifacts age out of
   use. The upgrade test's pinned release shows when they have. Reading
   `provenance.extractor.release` to place pre-edition artifacts more precisely
   is possible for bundled built-ins (question 4).
3. **Writers.** The SDKs (TypeScript, Python, .NET, Java, Go, Rust) write their
   editions from the generated constant, with an SDK conformance case. Built-ins
   follow in the next release.
4. **New facts.** A fact lands as a schema or vocabulary addition with its
   default or no-default kind and the next edition, and its extractor's stage
   registers it. No Engine or rule edits for absence.

## Effects on the three pull requests

Each becomes a declaration, and none touches the Engine:

- **#1821**: `placed` in `api-dotnet/v0`, no default. Its `ONE_SIDED` entry
  isn't needed.
- **#1828**: `fieldRefKind` in `api-dotnet/v0`, default `value`. An unchanged
  struct field from an old base is no change. `int F` → `ref int F` from an old
  base is `unknown` for that field (rule `unrecorded`), and CP0002 once the base
  is extracted at edition 3 or later.
- **#1830**: `refLike`, default `false`, omitted when false. Explicit `false`
  against missing is no change; an old base against a head where it's `true` is
  `unknown` for that type alone.

They can land before this proposal does, as they are; their special cases then
migrate in step 1.

## Migration of today's special cases

| Today                                                           | After                                                                                        |
| --------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `ONE_SIDED` (`printed`, and `placed` if #1821 lands)            | `printed`, `placed`: no-default facts in the schema; `ONE_SIDED` removed                     |
| `facts(d)`: absent booleans are false                           | schema `default: false`; the runtime normalizes                                              |
| `printedChanged`: both non-null; `changedFacts` drops `printed` | the runtime removes one-sided no-default facts before rules run                              |
| `nativeFact` null for absent                                    | normalized: a known fact has its default; an unknown one is reported by `unrecorded(change)` |
| `unrecordedTypeParameters` heuristic                            | stays until pre-edition artifacts age out, then removed                                      |
| `public-api-fidelity.md`'s "only `printed`" rule                | replaced by a link to the schema's declarations                                              |
| READMEs listing native facts                                    | each ecosystem's vocabulary; READMEs link to its reference page                              |

## Open questions

1. Editions plus `unrecorded`, or the explicit fact list (alternative D)?
2. The field names `editions` and `unrecorded`. "Revision" means a commit here,
   "version" a schema's major, and "vocabulary" is taken.
3. The annotation: an `x-projections` keyword on each property, or a `$defs`
   table of facts beside the schema?
4. Whether pre-edition artifacts should be placed by
   `provenance.extractor.release` for bundled built-ins, or whether "edition 1"
   is enough.
5. Whether the default comparator should show `unrecorded` facts differently
   from ordinary modifications. The `api` renderer already shows a modified
   item's changed facts; an unrecorded one would show as "not recorded in the
   base".
6. Which domain schema adopts it after `api/v0`. `database/v0`'s `namespace`,
   with its "default or unknown" absence, is the next candidate.
