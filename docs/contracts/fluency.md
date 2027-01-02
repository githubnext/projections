# Fluency

A pull request's base is often extracted by an older release than its head
([0203](../../.decisions/0203-ci-job-projects-own-commit.md)). When a fact is
missing on one side, the comparison has to know whether it means the fact's
default or that the extractor didn't know the fact yet. **Fluency** is how much
of a schema or vocabulary an extractor understands: a level, per schema and
vocabulary, that rises as facts are added. With it, a fact missing on one side
is never ambiguous
([0206](../../.decisions/0206-unknown-rather-than-a-guess.md)).

## Facts

A fact is a `data` field its schema or vocabulary declares with `since`, the
fluency level that added it. When its absence means a value, it also declares
that value as its `default`: `false`, `[]`, `{}`, or a value such as `"value"`.
Without a `default`, absence means the item's extractor didn't record it. A
field inside a fact's value that declares its own `since` is a nested fact: its
parent compares without it, and in a list of values the members compare by
position. Each published domain schema and vocabulary carries both keywords on
its properties; `since` is a keyword of Projections' own, so a strict validator
such as Ajv needs it registered (`keywords: ['since']`). A fact's meaning,
`since` and `default` never change within a major version; one that must change
is [replaced](../maintainers/schema-publishing.md#replacing-a-field). `api/v0`'s
`contract` facts are the first to declare fluency, at three levels: 1, what
every release recorded; 2, a TypeScript constant's `value` (0.5.0); and 3,
top-level `typeParameters`, a union constituent's `array` and `printed`
(0.11.0).

## What an extraction knows

An extraction states its level for each schema and vocabulary it follows that
has facts, and lists the facts of those levels it didn't record: for the whole
run (a stage a pipeline leaves out) or for one item (a declaration whose emit
failed).

```json
{
  "protocolVersion": 0,
  "schema": "api/v0",
  "fluency": {"api/v0": 3},
  "unrecorded": [["contract", "printed"]],
  "entities": [{"id": "…", "unrecorded": [["contract", "typeParameters"]], "data": {}}],
  "relationships": []
}
```

- A fact's path lists its keys under `data`; lists of values are passed through,
  so `["contract", "type", "union", "array"]` names the fact in every
  constituent.
- A fact is known for an item when its `since` is within the extraction's level
  and neither the run nor the item lists it in `unrecorded`.
- An extraction without `fluency` reads as level 1, where a later fact is known
  only for an item that writes a value for it. Level 1 holds only the facts
  every release recorded, so that reading claims nothing an older writer didn't
  record.
- The Engine refuses an extraction that states a level above the one it knows,
  saying what to do (`newer-fluency`: "api/v0 fluency 6; this CLI knows fluency
  3: update Projections"). It also refuses a level for a schema or vocabulary
  the extraction doesn't follow (`invalid-fluency`), a stated `fluency` that
  leaves out one it follows with facts (`missing-fluency`), a value for a fact
  above the stated level (`fact-beyond-fluency`), a value for a fact the run or
  the item lists (`unrecorded-value`), and a listed path that names no fact
  (`unknown-fact`). Each list holds 1 to 256 distinct paths of at most 32
  segments.
- `fluency` and both `unrecorded` lists are part of the digest.

## The rule

For each fact of a matched pair, after the volatile and presentation fields are
set aside:

| Known to   | Values                                    | Result                                                 |
| ---------- | ----------------------------------------- | ------------------------------------------------------ |
| Both sides | compared with absence read as its default | a change exactly when they differ                      |
| One side   | its default there, or absent              | no change from this fact                               |
| One side   | another value there                       | `modified`, with the fact in the change's `unrecorded` |
| Neither    | —                                         | ignored                                                |

A fact without a default compares only where both sides have a value. "No
change" from a fact one side doesn't know isn't proof of equality: an older
extraction can't report what it never recorded. A change lists each fact known
to one side only with a non-default value as `{path, side, value}` in
`unrecorded`, and is `unrecordedOnly` when those facts are the pair's only
difference ([comparisons](comparisons.md)). Until an ecosystem's vocabulary
types the facts under `api/v0`'s `contract.native`, that object is one fact,
compared whole.

## Writing it

An extraction that states its `fluency` claims every fact of its levels except
the ones it lists, so a writer states only what its code records. The SDKs with
the `fluency` tier (TypeScript, Python, Rust, Go, C# and Java; see
[extractor SDKs](extractor-sdks.md#sdk-consistency) for each one's names) state
it from the stages that ran:

- Each pipeline stage says which facts it writes (TypeScript's `Stage.facts`),
  each by its path, such as `["contract", "sealed"]`.
- Running a pipeline records the facts of each stage that ran without failing
  (`Context.recorded`), so a stage a team leaves out, or replaces with one that
  records less, leaves its facts unrecorded.
- `fluency(schema, vocabularies, recorded)` gives the extraction's `fluency`,
  the current level of the schema and each vocabulary with facts, and
  `unrecorded`, every fact of them no stage recorded, in order of path. It gives
  nothing for a schema without facts, and fails with the shared message when a
  recorded path names no fact, which a typo would.

The levels and facts come from one table every SDK generates from the published
schemas (`facts` in the SDK contract,
`packages/schemas/fixtures/sdk/contract.json`), and the `fluency` conformance
family holds each SDK to the same answers. An extractor that doesn't state its
`fluency` reads as level 1, as before.
