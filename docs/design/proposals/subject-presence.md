# Proposal: subject presence

Status: **in progress**. Phase 1 (the contract: schema, Engine and SDK helpers)
and Phase 2 (built-in extractors write `presence`) are implemented; the other
phases are proposals. Trigger:
[#373](https://github.com/githubnext/projections/issues/373).

A projection describes something: a workflow, a package manifest, a set of
schema files. Call that its subject. Sometimes a revision doesn't have the
subject at all. For example, the base of a pull request that adds a workflow
predates it. This proposal makes "the subject doesn't exist here" a fact that an
extraction states, so every surface can say "this change adds the workflow"
instead of "this workflow declares no jobs".

## The problem

In #373, a projection of `.github/workflows/release.yml` is compared across a
pull request that adds the file. The base side's pane says "No jobs. This
revision of the workflow declares no jobs." That's wrong: the file doesn't exist
there.

The information is there, but it gets lost on the way:

1. The `github-actions-jobs` extractor checks the file with `input_exists`,
   finds it missing, and returns an empty extraction. The SDK records the path
   in `missingInputs`.
2. The CLI turns `missingInputs` into a comparison notice: "the file doesn't
   exist at the base, so its contents show as added."
3. The viewer hides notices that mention paths, and the renderer never reads
   `missingInputs`. So the pane falls back to its "present but empty" copy.

For `github-actions-jobs`, "present but empty" can't even happen, because a
workflow with no jobs is an extraction error. So that empty state only ever
appears for an absent workflow, and its copy is wrong every time.

The underlying gap is in the model. `missingInputs` means "some declared input
is missing". It doesn't mean "what this projection describes is missing".
Consumers infer absence with a heuristic: `missingInputs` is nonempty and there
are no items. That misfires when only an auxiliary input is missing and the
subject is empty, for example tetragon policies with no `agentValuesPath`. It
also can't help extractors that never record missing inputs, such as glob-based
and custom extractors.

## The states

| State                                   | Representation                                                            |
| --------------------------------------- | ------------------------------------------------------------------------- |
| Projection not defined at the revision  | Pairing notices, unchanged. A fact about the definition, not the subject. |
| Subject absent                          | `presence: "absent"`, no items, at least one `missingInputs` entry.       |
| Subject present and empty               | `presence: "present"` and zero items.                                     |
| Subject partly present                  | `presence: "present"`, with `missingInputs` naming what's missing.        |
| Subject present, some items unreadable  | `present`, with `metadata.limitations`, unchanged.                        |
| Subject present but unreadable/invalid  | The extraction fails, unchanged. Absence is never a recovered failure.    |
| Presence not reported (older extractor) | `presence` omitted: unknown.                                              |

Presence is the only fact the protocol lacks, and it's binary. "Empty" is
present with zero items. "Partial" is present with `missingInputs` or
limitations. "Failed" means there's no extraction. Adding `empty`, `partial`, or
`failed` values would duplicate facts that already exist and permit
contradictions, such as `empty` with items.

There are three kinds of subjects:

- A single anchor, where one path names the subject: a workflow, a manifest, a
  project, a plan. It's absent when the anchor is missing.
- Multiple anchors, a list of paths or globs: schema files, routes files,
  tsconfigs, policy globs. It's absent when every anchor is missing. When only
  some are missing, it's present but partial.
- Repository-wide, where the subject is the repository or project itself: code
  statistics, a repository map. It's always present. An include glob that
  matches nothing is an empty selection, not an absent subject.

## The decision

Presence is one extraction-level fact, `presence`, which extractors set through
the SDK helpers. Its values are `present` and `absent`, and it's optional in
`extraction/v0`:

- `present`: the subject exists, though it may be empty.
- `absent`: the subject doesn't exist. The extraction has no entities or
  relationships, and `missingInputs` names at least one missing anchor.
- Omitted: not reported, which means unknown, never present. Consumers treat an
  omitted presence as unknown. They may fall back to the legacy heuristic (no
  items and some `missingInputs` means absent) and say so, or show nothing.

The Engine keeps `presence` exactly as written, either value, and includes it in
the canonical bytes. An extraction that omits it keeps the bytes and digest it
had before. Built-in extractors will always write it, so their digests change
once when they start. In `extraction/v1`, `presence` becomes required and the
heuristic goes away.

Other designs were rejected:

- Runner-detected presence from declared subject inputs. It would be a second
  source of truth beside the extractor's own discovery rules, defaults, and
  globs. It remains useful later as an optimization that produces the same
  extraction (Phase 4).
- The heuristic alone. It misfires on missing auxiliary inputs and can't see
  extractors that don't record missing inputs. It stays only as the fallback for
  unreported presence.
- A root "subject" entity. It would change every digest, show up as a spurious
  added or removed item, and force every renderer to special-case it.
- Failing the extraction when the subject is absent. That contradicts "absent
  isn't failed", and every pull request that adds a workflow would fail.
- Presence in runner-written provenance. It isn't part of the canonical bytes,
  and renderers don't receive it.
- A field on the comparison document. Comparators are pure functions over items,
  and the pair's state can be derived from the two extractions every comparison
  already carries.

The field isn't named `subject`, because that word already means what a host
shows (`ViewSubject`) and the CI event (the artifact's `subject`).

## Specification

### Schema

`extraction/v0` gains an optional `presence: "present" | "absent"`. Its JSON
Schema also requires that an `absent` extraction has no entities or
relationships, and has a nonempty `missingInputs`.

### Engine

- The Engine parses `presence` and keeps it as written. It rejects any other
  value (`invalid-presence`), an absent extraction with items
  (`absent-with-items`), and an absent extraction without missing inputs
  (`absent-without-missing-input`).
- `presence` is part of the canonical bytes when written.
- A presence difference between reruns is non-determinism: `vary` reports
  `/presence` beyond tolerance.
- One pure function derives the pair's state:
  `projections_engine::presence_change`, the `presence` operation, and
  `engine.presence(before, after)` in JavaScript, native and Wasm alike. Each
  side is `present` or `absent` as reported. An omitted side is inferred
  `present` when it has items, since an absent extraction can't have any. It's
  inferred `absent` when it has no items and names missing inputs, which is the
  legacy heuristic. Otherwise it's `unknown`. The result is
  `{before, after, change, inferred}`, where `change` is `added`, `removed`,
  `absent`, `present`, or `unknown` (when either side is unknown). `inferred` is
  true when either side was inferred.
- `presenceChange` and `extractionPresence` in `@githubnext/projections-schemas`
  mirror the function for synchronous callers such as a renderer's first paint.
  The `presence` cases of the shared conformance corpus
  (`packages/schemas/fixtures/conformance.json`) hold the Engine, native and
  Wasm, and the mirror to the same answers.

### SDK helpers

- In Rust, `Context::subject_exists(path)` and
  `Context::subject_matches(glob, files)` check an anchor of the subject. When
  none exists, `Context::finish` records them in `missingInputs`; once one
  exists, those checked beside it aren't missing. `Context::finish` writes
  `presence` when any anchor was checked: `absent` when none exists, `present`
  otherwise. It fails when none exists and the extractor returned items. An
  extraction that sets `presence` itself keeps its own value. `input_exists`
  stays for auxiliary inputs and never affects presence.
- In Node, `request.subjectExists(path)` and `request.subjectMatches(glob)` do
  the same over `request.files()`, and `extraction()` and `result()` fill in
  `presence` and `missingInputs`.
- In Python, `request.subject_exists(path)` and `request.subject_matches(glob)`
  do the same.
- `packages/schemas/fixtures/extractor-helpers.json` holds the Node and Python
  helpers to the same behavior and messages. Globs use the Rust SDK's grammar.

### Pair wording and presentation (Phase 3)

- Added (absent before): "`release.yml` is new at `d0c4770e`. It doesn't exist
  at `2749e6e7`, so everything in it shows as added."
- Removed (absent after): "`release.yml` is removed at `d0c4770e`. It exists at
  `2749e6e7`, so everything in it shows as removed."
- Absent on both sides: "… doesn't exist at A or B, so there is nothing of it to
  compare."
- Unknown: today's notices, unchanged.
- An absent pane shows an absent state, such as "Workflow not added yet" or
  "Workflow removed", rather than the renderer's empty state. A present, empty
  pane keeps the renderer's own copy, which is then accurate.
- Hosts show presence as structured UI (a chip or pane label: "Added in this
  change"), not as a notice string, so a viewer that hides paths still shows it.
- Sweeps don't count a cell that's absent on both sides as an unchanged
  judgment. They count added and removed cells separately.

Comparisons stay item-level: a subject that goes from absent to present still
shows every item as added.

## Migration

- **Phase 0**: fix #373 without a schema change. The kit and viewer use the
  heuristic.
- **Phase 1**: the contract. Add the schema field, Engine parsing, validation,
  encoding, the rerun check, and the pair-state function (native, Wasm, and the
  TypeScript mirror). Add the SDK helpers in Rust, Node, and Python, plus
  documentation. Existing extractions keep their digests.
- **Phase 2**: built-in extractors write `presence` on every extraction, both
  values. Anchors switch from `input_exists` to `subject_exists`; auxiliary
  inputs keep `input_exists`. Repository-wide extractors write `present`.
  Built-in digests change once. Discovery that finds nothing (Prisma, Rails,
  NuGet, Xcode, Tetragon and agentic-workflow globs) is absent rather than an
  error or a silent empty extraction, and a Django settings module with no file
  anywhere in the revision is absent.
- **Phase 3**: consumers prefer `presence`: CLI notices and `check`, the kit and
  hosts, sweeps, the CI summary, and PNG snapshots. They fall back to the
  inferred state only when `presence` is omitted.
- **Phase 4** (deferred): descriptor-declared subject inputs, a runner short
  circuit that skips launching toolchains when the subject is absent, and rename
  following.
- **v1**: `presence` is required, and inference is removed.

## Renames (deferred)

A definition names one path. When a pull request renames `ci.yml` to
`build.yml`, the head side shows as absent and everything shows as removed.
Later, a descriptor could declare its subject inputs. When a declared subject
path is absent on one side, the runner could then ask Git for a rename and rerun
that side with the input remapped. It would record the followed path in
provenance and keep the extraction `present`. Presence stays binary: movement is
a fact about the pair, not about one revision.

## Open questions

- Older readers reject extractions with `presence`, because extraction objects
  are closed. Only artifacts from newer CLIs are affected. That's the same
  exposure `missingInputs` had.
- Should `projections check` still fail when only an auxiliary input is missing?
  Today it fails on any missing input, and this proposal keeps that behavior.
