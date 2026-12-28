# Fact editions: a fact missing on one side is never ambiguous

Status: proposed. Its design questions are settled ([Settled](#settled));
nothing here is implemented yet. Decision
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

## The problem, in four .NET facts

Each of these adds a `.NET` fact under `contract.native`, which `api/v0` doesn't
type. Each extractor documents its native facts in prose, and
`api-compatibility` reads them with `nativeFact(d, key)`, which returns null for
both "absent" and "unknown".

- [#1821](https://github.com/githubnext/projections/pull/1821) (merged) adds
  `native.placed`, where each generic parameter a member names sits. With an
  older base, every generic member would read as changed, so it adds the path,
  with its `supertypes` and `constraints`, to the Engine's one-sided allowlist,
  `ONE_SIDED`, beside `printed`, and `api-compatibility` drops `native.placed`
  from the facts it lists as changed.
- [#1830](https://github.com/githubnext/projections/pull/1830) (merged) adds
  `native.refLike`, written only when true. When one side lacks it, the rules
  read the struct header in the signature instead (`oneSidedNative` with
  `dotnetStructKind`), and the fact counts only when the header differs.
- [#1929](https://github.com/githubnext/projections/pull/1929) (merged) adds
  `native.scoped`, the names of a member's `scoped` parameters, left out when
  there are none. Without it, the rules read `scoped` from the signature
  (`dotnetSignatureScoped`), so an older extraction beside a newer one with the
  same `scoped` parameters is `compatible`.
- [#1828](https://github.com/githubnext/projections/pull/1828) (open) adds
  `native.fieldRefKind`, written only for byref fields. When it's missing, the
  rules read the leading modifiers in the field's signature.

Each pull request reasoned about mixed-version comparisons on its own, and they
reached three mechanisms: an Engine allowlist, a rule that ignores a one-sided
fact, and a per-fact reading of the signature text. All are correct within their
own fact. But the signature fallbacks work only because Roslyn happens to write
those modifiers in the signature; a fact the signature doesn't spell out has no
fallback. And nobody can tell from the schema which answer a fact gets.

## Where one-sided handling lives today

**Engine.** `packages/engine/src/volatility/assess.rs` has `ONE_SIDED`:
`contract.printed`, .NET's `contract.native.placed` with its `supertypes` and
`constraints`, and TypeScript's `contract.native.privateMembers` and
`staticPrivateMembers`. `NESTED` applies the same paths inside a .NET record's
`contract.native.generated` members. `one_sided` adds a listed path to the skip
set when exactly one side has it. `assess` (change detection) and `same_content`
(the integrity check that stops a comparator from hiding an unchanged item,
`packages/engine/src/comparison/integrity.rs`) both apply it. Every other path
compares strictly: absent and present differ. The Engine's typed `api/v0` record
(`packages/engine/src/data_rules/api.rs`) knows each contract fact's type but no
defaults, and rejects an unknown contract field. So today's readers must learn a
fact before any writer writes it.

**Comparators.**

- `api-compatibility.comparator.yaml`, `facts(d)`: "Absent booleans are false".
  This is a default convention in the rules, matching the schema's prose.
- `printedChanged`: "both sides have it and it differs"; `modified` also removes
  `printed` and `native.placed` from `changedFacts`. This is the comparator half
  of `ONE_SIDED`.
- `oneSidedNative(before, after, key)`: whether only one side has a native fact.
  `modified` drops a one-sided `native.privateMembers` and
  `native.staticPrivateMembers`, and a one-sided `native.refLike` when the
  struct header (`dotnetStructKind`) is the same on both sides.
- Signature fallbacks: `dotnetSignatureScoped` reads `scoped` from the signature
  when `native.scoped` is absent, and `unrecordedTypeParameters` decides that an
  extraction predates `typeParameters` when its signature's header writes `<…>`.
  Each is a reading of an old extraction's text, specific to one fact.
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
([#1848](https://github.com/githubnext/projections/pull/1848),
`tools/scripts/upgrade.mjs`) extracts every built-in's fixtures with the release
`tools/scripts/upgrade/release.json` pins and with this checkout, then compares
them with this checkout. When it landed, pinned to v0.12.0, it ran 84 checks
with one known failure, an ID scheme change (`workspace-dependencies`), not a
fact. It is where a new fact without a one-sided answer shows up: as an identity
failure such as `data.contract.native.refLike: absent → false`.

## Proposal

### 1. The schema declares each fact

Every optional fact in a domain schema or vocabulary declares how it compares
when one side doesn't have it. Whether a fact has a default is whether its
schema property has `default`; there's no separate marker:

- **With a `default`**: absent means this value. Extractors omit it, and
  comparison reads an absent fact as its default on both sides. So
  `refLike: false` and no `refLike` are the same. `readonly: false`,
  `static: false`, `fieldRefKind: "value"`, `refLike: false` and `scoped: []`
  are this kind.
- **Without a `default`**: absent means "not recorded for this item", never a
  value, so one side's absence says nothing. `printed` (emit can fail for one
  declaration) and `placed` (derived from names the extraction already holds)
  are this kind. This is today's `ONE_SIDED`, declared where the fact is.

Each fact also declares the **edition** that introduced it (below), as a plain
keyword of our own, `since`, on its schema property. JSON Schema ignores
keywords it doesn't know, so `since` needs no prefix and no annotation
vocabulary, and a consumer's validator reads the schema as before:

```json
"refLike": {
  "type": "boolean",
  "default": false,
  "since": 3,
  "description": "…"
}
```

The repository's own strict schema test, which rejects unknown keywords,
registers `since` as a known one.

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
unknown. The declaration as written stays available beside the normalized facts,
for the legacy fallbacks of rollout step 2. Rules also get one primitive,
`unrecorded(change)`, the paths above. `api-compatibility` adds one rule,
`unrecorded`: each unrecorded fact adds an `unknown` finding beside the findings
for the facts that did change, as a one-sided `printed` does today. The message
reads like "The base's extractor (api-dotnet edition 2) didn't record
`native.refLike`, which the head records as `true`; re-extract the base to
classify it". Ordinary rules never see an unrecorded fact as a value, since the
runtime removes it. The existing order of levels (`compatible`, `additive`,
`unknown`, `breaking`) then decides the declaration: a proven break stays
`breaking`, and otherwise the uncertainty outranks a compatible or additive
change on the same declaration, such as a visibility expansion. `unknown`
applies to that declaration alone.

The default comparator and the `api` renderer show an unrecorded fact as not
recorded in the base (or the head), with the side's value, never as an ordinary
`old → new` modification. It's an honest unknown: the item may not have changed
at all. A modified item still shows each fact that did change with its old and
new value beside it.

An extraction whose edition is newer than the reader's is refused with a clear
message ("api/v0 edition 6; this CLI knows edition 4: update Projections"). This
replaces today's "unknown contract field". Readers still come first.

### 4. The upgrade test stays as the guardrail

The upgrade test ([#1848](https://github.com/githubnext/projections/pull/1848))
compares the pinned release's extractions of every built-in fixture with this
checkout's. A fact that lands without a declaration shows up there as an
identity failure naming the path (`absent → …`), before any user sees it.

A declared fact can differ too: a fixture that exercises its non-default value
is `modified` and `unknown` against a release that predates it, which is the
declared answer, not a regression. So the test becomes edition-aware. Its
identity check accepts a change whose only differences are `unrecorded` facts
the released extraction's editions don't include, and fails on any other
difference. Its pair check compares each declaration's level and every finding's
level and rule (`tools/scripts/upgrade/verdicts.mjs`), so both of its
comparisons have to see the same facts. Its reference, new → new, uses the new
extraction of the before side reduced, item by item, to what the released
extraction records: each fact the released item doesn't write removed, its
`editions` lowered to the released ones and the released `unrecorded` copied.
Then the mixed-version comparison and the reference read the same facts the same
way, legacy omissions included, and must agree finding for finding: an
independent finding, such as a CP0002 beside an `unrecorded` one, still has to
match even when it's the only one left. Neither adds to the known failures,
which only shrink ([0011](../../../.decisions/0011-debt-only-steps-down.md)); an
undeclared fact still fails as before.

## Alternatives

**A. The status quo: an allowlist plus per-rule handling.** It works when each
author remembers, and four .NET facts got three different mechanisms. It also
hides changes: a path in `ONE_SIDED` is skipped whenever one side lacks it, so
if the head's value is one the base's extractor couldn't have seen, the change
is silently nothing. 0043 forbids exactly that. And the allowlist lives in the
Engine, so third-party extractors can't add their facts to it.

**B. Defaults alone, with no editions.** The schema declares defaults, and an
absent fact always means its default. This fixes #1830's `false` against missing
and #1828's unchanged struct. But it gives **false breaks** when an old
extractor couldn't see a non-default value. Take an unchanged `ref int F` with a
base extracted before `fieldRefKind`: the base reads as the default `value`, the
head records `ref`, and the comparator reports `value → ref`, CP0002, on an API
nobody changed. A false `breaking` is worse than an honest `unknown`: reviewers
learn to ignore the label (0017). Defaults are half of the answer; editions are
the other half.

**C. The producer's version, plus a minimum extractor version per fact.** The
saved document's `provenance.extractor.version` (or `release`) is compared with
a version on each fact. It needs no new envelope field. But raw extractor output
has no provenance, and saved documents from command extractors have no release.
Extractors are versioned per ecosystem (0018, 0048), and some are third-party,
so each fact would need a version per extractor ID, kept in the schema or the
Engine for extractors we don't own. And it can't express a dropped stage. It
would be workable for our bundled built-ins alone.

**D. The full set of recorded facts in each extraction.** For example
`"facts": ["contract.readonly", "contract.native.refLike", …]`. It is exact, it
handles dropped stages, and it assumes no ordering. But it costs a list of paths
in every extraction (dozens for `api/v0` with a vocabulary), and an extractor's
list can drift from what it writes unless the SDK derives the list from the
stages that ran. Editions plus `unrecorded` say the same thing compactly,
because facts are only ever appended (0012).

**E. Placing an extraction without editions by its provenance release.** For
bundled built-ins, `provenance.extractor.release` could map an old artifact to
the edition its release wrote. But raw extractor output and command extractors
carry no release, so it would be a second path to the same answer that covers
only our extractors. An extraction without editions reads as edition 1 instead.

**Chosen:** editions plus `unrecorded` (this proposal), with each fact's `since`
and, where it has one, its `default` declared on its schema property.

## Contract and schema shape

- `extraction/v0.json`: two optional envelope fields, `editions` (an object from
  schema or vocabulary ID to a positive integer) and `unrecorded` (unique fact
  paths, each a dotted path under `data`). Both are part of the digest. Since
  the envelope has `additionalProperties: false`, readers must ship first.
- Domain schemas and vocabularies: on each optional fact's property, `since`
  (the edition that added it, a positive integer) and, when it has one, the
  standard `default`. Nothing else marks a fact: a property without `default` is
  a fact without one. A schema's current edition is the highest `since` among
  its facts, which the generator computes for the SDKs' constant; no top-level
  keyword repeats it. `since` is a plain keyword, with no `x-` prefix and no
  `x-projections` object: JSON Schema ignores unknown keywords, and the
  repository's strict schema test registers it.
- The comparison schema: `unrecorded` on a change, optional, present exactly
  when a fact differs because one side didn't know it.
- The comparator rule language: normalized declarations, and the
  `unrecorded(change)` function. Nothing else; rules stop handling absence.

## Rollout

1. **Readers.** The Engine and the comparator runtime accept `editions` and
   `unrecorded`, read each fact's `since` and `default`, normalize, and report
   `unrecorded`. `api/v0` and the new ecosystem vocabularies declare every
   current fact with `since: 1` and, where it has one, its `default`. The
   current set is **edition 1**. Nothing writes `editions` yet.
2. **Old extractions.** An extraction without `editions` is read as edition 1:
   the facts of the last release before this lands, each absent one read as its
   default, as the rule above says. Nothing places it by its provenance release
   (alternative E). So a real change such as `readonly` becoming true still
   classifies against an old base. But releases before edition 1 lack some of
   its facts, such as `printed`, `typeParameters`, `refLike` and `scoped`, where
   reading absence as the default could mislead. `printed` and `placed` have no
   default, so their absence says nothing anyway. For the others, the rules keep
   the declaration as written beside the normalized facts, so a signature
   fallback (`unrecordedTypeParameters`, `dotnetStructKind` for `refLike`,
   `dotnetSignatureScoped`) still sees that an extraction without `editions`
   doesn't write the fact and reads the signature instead. An unchanged
   `ref struct` from such a base against a head that records `refLike: true` is
   then `modified`, as today, and the fallback classifies it `compatible`, never
   a break. The fallbacks stay until such artifacts age out of use; the upgrade
   test's pinned release shows when they have.
3. **Writers.** The SDKs (TypeScript, Python, .NET, Java, Go, Rust) write their
   editions from the generated constant, with an SDK conformance case. Built-ins
   follow in the next release.
4. **New facts.** A fact lands as a schema or vocabulary addition with the next
   edition as its `since` and, if it has one, its `default`, and its extractor's
   stage registers it. No Engine or rule edits for absence.
5. **`database/v0` next.** After `api/v0`, `database/v0` adopts editions, which
   lets its `namespace` fact split its two meanings of absence (the default
   namespace, or unknown) at a new edition.

## Effects on the .NET facts

Each becomes a declaration in `api-dotnet/v0`, and none needs the Engine:

- **#1821** (merged): `placed`, with no `default`. Its `ONE_SIDED` entries and
  the comparator's `native.placed` exclusion go away.
- **#1830** (merged): `refLike`, `default: false`, omitted when false. Explicit
  `false` against missing is no change. Against a base from a release that
  predates it, a head's `true` reads as a change from `false`, and its signature
  fallback reads the struct header to settle it (rollout step 2). Its
  `oneSidedNative` exclusion goes away, and the fallback stays only for
  pre-edition artifacts.
- **#1929** (merged): `scoped`, `default: []`. The same: its signature fallback
  stays only for pre-edition artifacts.
- **#1828** (open): `fieldRefKind`, `default: "value"`. If it lands before the
  readers, it's in edition 1 and its signature fallback stays for pre-edition
  artifacts, as the others' do. If it lands after, at a later edition, an
  unchanged value field from a base at an earlier edition is no change, and
  `int F` → `ref int F` from such a base is `unknown` for that field (rule
  `unrecorded`), then CP0002 once the base is extracted at an edition that
  includes the fact.

These pull requests land, or have landed, as they are. Moving their special
cases onto editions is part of this work, in rollout step 1, not theirs.

## Migration of today's special cases

| Today                                                                     | After                                                                                        |
| ------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `ONE_SIDED` and `NESTED` (`printed`, `placed`, `privateMembers`, …)       | facts without a `default` in the schema; `ONE_SIDED` and `NESTED` removed                    |
| `facts(d)`: absent booleans are false                                     | schema `default: false`; the runtime normalizes                                              |
| `printedChanged`: both non-null; `changedFacts` drops `printed`, `placed` | the runtime removes one-sided facts without a `default` before rules run                     |
| `oneSidedNative` exclusions (`refLike`, `privateMembers`, …)              | removed; the runtime normalizes or reports `unrecorded(change)`                              |
| `nativeFact` null for absent                                              | normalized: a known fact has its default; an unknown one is reported by `unrecorded(change)` |
| signature fallbacks (`unrecordedTypeParameters`, `refLike`, `scoped`)     | stay until pre-edition artifacts age out, then removed                                       |
| `public-api-fidelity.md`'s "only `printed`" rule                          | replaced by a link to the schema's declarations                                              |
| READMEs listing native facts                                              | each ecosystem's vocabulary; READMEs link to its reference page                              |

## Settled

1. **Editions plus `unrecorded`**, not the explicit fact list (alternative D).
2. **The envelope names** are `editions` and `unrecorded`. "Revision" means a
   commit here, "version" a schema's major, and "vocabulary" is taken.
3. **The annotation** is a plain `since` keyword on each fact's property, beside
   the standard `default` where the fact has one. There's no `x-projections`
   keyword, no `x-` prefix, no kind marker and no `$defs` table of facts.
4. **An extraction without editions reads as edition 1.** Nothing places it by
   `provenance.extractor.release` (alternative E).
5. **Display.** The default comparator and the `api` renderer show an unrecorded
   fact as not recorded in the base, an honest unknown, distinct from an
   ordinary modification.
6. **Next schema.** `database/v0`, for its `namespace` fact, adopts editions
   after `api/v0`.
