# Subject absence in Projections: a domain-model report

Source: cloud research session 51d06d4e ("Subject absence research"), read-only. Trigger: githubnext/projections#373. Citations are `path:line` in githubnext/projections.

## Summary

1. The data to tell "absent" from "empty" already exists for most built-ins: 24 extractors record the missing subject in `missingInputs` and return an empty extraction; the CLI and Inspector turn that into notices.
2. #373 happens because that signal is dropped twice: the `github-actions` renderer ignores `missingInputs` (`packages/renderers/github-actions/src/view.tsx:162`), and the `projections view` viewer hides every notice that mentions a path (`packages/host/inspector/src/app/projection-status.tsx:80`, `page.tsx:24`), so the notice "`v2-router.yml` doesn't exist at `2749e6e7`…" never appears.
3. For github-actions-jobs, "present but empty" can't happen (`ensure!(!jobs.is_empty(), …)`, `github-actions-jobs/src/lib.rs:50`), so the "No jobs" empty state only ever shows for an absent workflow.
4. The underlying modelling gap: `missingInputs` means "some declared input is missing", not "the thing this projection describes is missing". Consumers infer absence with a heuristic (`missingInputs ≠ ∅ ∧ no entities`, `artifact/comparison.rs:362`). It misfires when an auxiliary input is missing and the subject is empty, and it isn't available at all for glob-selected and custom extractors that don't record missing inputs.
5. Model presence as one binary, extraction-level fact: present or absent. Treat "empty", "partial" and "failed" as separate facts that are already represented: zero items, `missingInputs`/`limitations`, and no extraction at all.
6. Recommendation: add an optional `presence: "absent"` field to `extraction/v0`, omitted when the subject is present, so existing digests don't change. The engine validates it (an absent extraction has no items and names at least one missing input). Extractors set it through a new SDK `subject_exists` helper (Rust, Node and Python). Every surface derives `added`, `removed` or `absent` from the pair.
7. Don't name it `subject`. That word already means "what a host shows" (`ViewSubject`, `host/core/src/model.ts:29`) and "the CI event" (`ArtifactSubject`).
8. Comparisons stay item-level (absent→present remains "everything added"). The added/removed/absent transition comes from a single function, mirrored in Rust and TypeScript and kept in sync by a shared fixture. That function drives the notices, a host presence chip, the kit's absent empty state, the summary bar, PNGs, sweeps and the PR summary.
9. Migration: Phase 0 fixes #373 with no schema change (kit and viewer use the existing heuristic). Phase 1 adds the schema, engine and SDK changes. Phase 2 is a mechanical built-in sweep (`input_exists` becomes `subject_exists` on subject anchors). Phase 3 updates consumers. Phase 4 is deferred: descriptor-declared subject inputs for runner short-circuits and rename following.
10. Renames fit later as "presence present + the runner remapped the subject input". This needs the descriptor `subject` declaration that `catalog::scope`/`per_file_input` already hard-code (`extractors/catalog/src/lib.rs:141-180`).

---

## 0. Why #373 happens even though the data exists

At base `2749e6e7`, the definition's `workflowPath` names a file that doesn't exist. What happens:

| Step | Code | Result |
|---|---|---|
| Extractor checks the subject | `github-actions-jobs/src/lib.rs:43-46`: `if !cx.input_exists(path)? { return Ok(extraction("dag/v0", vec![], vec![], Some(metadata))); }` | Empty extraction. |
| SDK records it | `extractors/sdk/src/context.rs:358-384` (`input_exists` → `missing_input`; `finish` writes `missingInputs`), applied in `sdk/src/entry.rs:44` | `missingInputs: [".github/workflows/v2-router.yml"]` |
| CLI builds the comparison notice | `cli/src/artifact/comparison.rs:251, 334-357` | "`.github/workflows/v2-router.yml` doesn't exist at `2749e6e7`, so its contents show as added." Stored in the saved comparison's `notices`. |
| Viewer drops the notice | `host/inspector/src/app/projection-status.tsx:80`: `.filter(notice => !viewer \|\| !mentionsPath(notice))`; `mentionsPath` (`app/page.tsx:24-45`) matches `a/b/` runs and `*.yml` | In `chrome: 'viewer'` (`projections view`) the notice isn't shown. |
| Renderer decides the pane is empty | `renderers/github-actions/src/view.tsx:162`: `if (!graph.nodes.length) return <EmptyDomain title="No jobs">This revision of the workflow declares no jobs.</EmptyDomain>` | Wrong explanation. The renderer receives `init.before`, which includes `missingInputs` (`renderers/sdk/src/protocol/messages.ts:15-37`), but doesn't read it. |

Because "declares no jobs" is an extraction error (`github-actions-jobs/src/lib.rs:50`), that empty state is reachable only when the workflow is absent. The copy is wrong every time it appears.

Separately, #373 also asks for clearer base→head direction. Pane labels show only the revision name; "Before revision:" is screen-reader-only (`host/core/src/stage/labels.tsx:38-45`). That's adjacent to this report and gets only a brief mention in §5.7.

---

## 1. The states, and which ones are really distinct

| State | Today | Proposed representation |
|---|---|---|
| Projection not defined at the revision | Pairing notices; CI statuses `head-only`/`base-only` (`docs/contracts/saved-documents.md:95-104`; `docs/contracts/comparisons.md:375-388`) | Unchanged. It's about the definition, not the subject. |
| Subject absent (anchor file, folder, module or glob not in the revision) | Empty extraction plus `missingInputs`, for extractors that check. Otherwise an empty extraction or a failure. | `presence: "absent"`, no items, and at least one `missingInputs` entry. |
| Subject present, empty | Empty extraction, indistinguishable from absent | Presence omitted (present) and zero items. Derived, never declared. |
| Subject partially present (some of several anchors missing, or an auxiliary input missing) | Items plus `missingInputs` | Present, with `missingInputs` listing what's missing. |
| Subject present, some items unreadable (#352, #374) | Items plus `metadata.limitations`, shown under About → "Diagnostics and limitations" (`host/core/src/ui/about.tsx:13-20, 85-110`) | Unchanged: present with limitations. |
| Subject present, unreadable or invalid | Extraction fails (nonzero exit, no document). Batch/CI status `error`. | Unchanged. It's never encoded inside an extraction, per #326 ("Absent isn't failed") and `docs/contracts/extractors.md` ("never recover by emitting a valid-looking empty extraction"). |

Conclusion: presence is the only missing fact, and it's binary. "Empty" is `present ∧ 0 items`. "Partial" is `present ∧ (missingInputs ∨ limitations)`. "Failed" means there's no extraction. Adding `empty`/`partial`/`failed` statuses would duplicate facts that already exist and allow contradictions, such as `empty` with items.

Subject cardinality:
- Single anchor: one path names the subject (a workflow, a manifest, a project, a plan, a snapshot). Absent means the anchor is missing.
- Multiple anchors: a list of paths or globs (schema files, routes files, assets files, tsconfigs, policy globs). The subject is absent when every anchor is missing. When some are missing it's present but partial.
- Repository-wide: the subject is the project or repository itself (code statistics, repository map, Terraform modules, command output). It's always present. Include globs that match nothing describe an empty selection, not an absent subject.

---

## 2. Built-in extractor inventory

`mi` means the extractor calls `input_exists`/`missing_input` (that is, records `missingInputs`). "Absent →" describes behavior today. "Anchor" lists the inputs that would become `subject_exists` calls.

| Extractor | Cardinality | Anchor input(s) → absent behavior today | Empty | Invalid |
|---|---|---|---|---|
| github-actions-jobs | single | `workflowPath` → empty + mi (`src/lib.rs:44`) | error "declares no jobs" (`:50`) | error (YAML, needs cycle `:72`) |
| cargo-dependencies | single | `metadataPath`/`manifestPath` (default `Cargo.toml`) → empty + mi (`src/lib.rs:46`) | items for the root package | error |
| rust-public-api | single | rustdoc JSON or manifest → empty + mi (`src/lib.rs:68`) | empty API | error |
| swift-package-dependencies | single | package → empty + mi (`src/lib.rs:53`) | — | error |
| swift-public-api | single | package or graphs → empty + mi (`src/lib.rs:71`) | — | error |
| go-public-api | single + multi | `{module}/go.mod` → empty + mi (`src/lib.rs:51`); local package patterns filtered with mi (`:67`) | empty API | error |
| workspace-dependencies | single | `{root}/package.json` → empty + mi (`src/lib.rs:59`) | root package only | error |
| nestjs-di | single | `snapshot` (`src/lib.rs:50`), declared config (`:68`) → empty + mi | — | error |
| spring-di | single | `snapshot` (`src/lib.rs:245`), `project` dir (`:253`) → empty + mi | — | error |
| dotnet-public-api, dotnet-di, efcore-schema | single | via `dotnet-support/src/lib.rs:80-110`: `snapshot`, `project`, assembly → `absent()` empty + mi | — | error |
| terraform-infrastructure | single | `planJsonPath` (`src/lib.rs:72`), `planPath`/`directory` (`src/native.rs:15,23`) → synthetic empty plan `ABSENT` (`lib.rs:86`) + mi | no resources | error |
| azure-what-if | single (+aux) | `whatIfJsonPath` (`src/lib.rs:77`), `templateFile` (`native.rs:15`) → empty + mi. Aux: `templateJsonPath` (`lib.rs:83`) | no changes | error |
| scip-file-references | single | `index` (`src/lib.rs:65`) or indexer `prefix` (`:71`) → empty references + mi | — | error |
| pre-exported database snapshots (SDK) | single | `inputs.snapshot` → empty `database/v0` + mi (`sdk/src/values.rs:162-168`) | — | error |
| prisma-schema | multi | each of `schema`/`schemas` → skipped + mi (`src/lib.rs:75`). Discovery mode with no `.prisma` files is an error (`:60-69`); a folder with none is an error (~`:86`) | — | error |
| rails-routes | multi | selected route files → mi (`src/lib.rs:174`) | — | error |
| rails-schema | multi (+aux) | schema files → mi (`src/lib.rs:203`). Aux: inflections file (`:221`, which uses `unwrap_or(false)` and so swallows errors) | — | error |
| nuget-dependencies | multi | `assetsPaths` (`src/lib.rs:60`; a Git-ignored file is an error), `projects` (`:90`) → mi | — | error |
| openrewrite-data-tables | multi | `tables` dirs/files → mi (`src/lib.rs:105`) | — | error |
| xcode-modules | multi | `projects/*.xcodeproj/project.pbxproj` → mi (`src/lib.rs:118`) | — | error |
| typescript-public-api | multi | `tsconfig`/`tsconfigs`/`entrypoints` → mi via `typescript-support/src/lib.rs:73-120`; none present → empty API (`typescript-public-api/src/lib.rs:35-41`) | empty API | errors on public-API type errors only (#352) |
| tetragon-policies | multi (+aux) | `paths` globs: unmatched → `missing_input` (`src/sources.rs:97-107`), filter (`lib.rs:136`); helm `chart` (`sources.rs:39`). Aux: `agentValuesPath` (`lib.rs:95`), `kernelProfilesPath` (`:101`) | no policies; renderer says "This revision declares no policies." | broken or duplicate policies skipped as limitations (#374) |
| github-agentic-workflows | multi (globs) | `paths` (default `.github/workflows/*.md`): no mi. Unmatched globs give a silent empty extraction (`src/lib.rs:69-78`) | renderer: "This revision declares no agentic workflows." | error (front matter, `document.rs:39`) |
| django-schema | single (module) | `settings` module: no mi. An absent module fails in the Python helper (unverified message) | — | error |
| code-statistics | repository-wide | `include`/`exclude` globs; no mi | empty | per-file skips |
| repository-map | repository-wide | `include`/`exclude`; no mi | empty | — |
| terraform-modules | repository-wide | `include`/`exclude` `.tf` globs; no mi | empty | error (`configuration.rs:167`) |
| command-output | n/a | runs `commands` in both revisions; subject = command output | renderer: "No output was captured for this revision." | command failure is an extraction failure |
| renderer-scenarios, catalog | n/a | — | — | — |

Notes:
- Explore makes the #373 case common. `catalog::per_file_input("github-actions-jobs") = "workflowPath"` (`catalog/src/lib.rs:174-180`) proposes one projection per workflow file. Every PR that adds a workflow, or a projection for it, compares an absent base with a present head.
- `catalog::scope` (`catalog/src/lib.rs:141-163`) already hard-codes which inputs name the files a built-in reads, but only for four extractors. That's the same knowledge a declared "subject input" would need (§4, option B).
- Custom extractors: the Node helper (`packages/sdk/src/extractor/result.ts:25`, `cli/node/extractor.mjs:29`) and the Python helper (`cli/python/projections/__init__.py:37-38`) accept `missingInputs`/`missing_inputs`, but neither has an "exists" helper. `docs/guides/first-extractor.md:196-207` tells authors to "opt into the same behavior by setting `missingInputs`".
- `projections check` fails whenever the checked revision has any missing input: "Declared input does not exist at … Fix the projection's inputs." (`cli/src/check/projection.rs:133-137, 206-219`). It doesn't distinguish a missing subject from a missing auxiliary input.

---

## 3. How each layer handles it today

3.1 Protocol and SDKs
- Contract: `missingInputs` holds declared inputs absent at the revision. They're sorted, deduplicated and capped at 256, and are part of the canonical bytes and digest (`docs/contracts/extractions.md`; `packages/schemas/src/typebox/extraction.ts:176-183`). There's no notion of which input is the subject.
- Rust SDK: `Context::exists`, `input_exists`, `missing_input`, `missing_inputs` and `finish` (`extractors/sdk/src/context.rs:342-385`). `finish` runs on every result (`sdk/src/entry.rs:44`).
- Node and Python helpers: pass-through only. The behavior and messages they share are pinned by `packages/schemas/fixtures/extractor-helpers.json`.

3.2 Engine
- Extraction objects are closed. `missingInputs` is one of eight allowed fields (`engine/src/parse/extraction.rs:22-36`), and unknown fields are rejected. It's parsed at `:52` and `:141-160`, encoded (and dropped when empty) at `parse/encode.rs:151`, and compared in the volatility rerun check at `volatility/rerun.rs:87`.
- The default comparator is purely item-level. Absent→present gives one `added` change per item. `review` counts reviewable changes (`engine/src/review.rs:16-90`). Nothing at document level describes the subject.

3.3 CLI comparison, notices and text output
- Notice wording: `artifact/comparison.rs:290-366`. It covers added, removed and both-absent, and for a single extraction says "Projection `x` has nothing to show at `rev`: … doesn't exist there." (the `missingInputs ∧ no entities` heuristic, `:362`).
- `render::comparison` prints `Note: …` lines and "N changes in M steps: 7 added" (`cli/src/render/mod.rs:114-170`). `projections show` adds the single-extraction notice (`commands/show.rs:224`, `render/mod.rs:77`).

3.4 Renderers and kit
- `RendererProps` (`renderers/kit/src/react/shell/props.ts:38-66`) carries `init`, `model`, `comparing`, `pane`… but has no presence. `init` includes both raw extractions, so `missingInputs` is reachable.
- `EmptyDomain({title = 'No visible entities', children})` (`kit/src/react/components.tsx:347-356`) is presentation only.
- Renderer empty-state strings that would all misdescribe an absent subject: github-actions "No jobs / This revision of the workflow declares no jobs." (`view.tsx:162`); runtime-policy "This revision declares no policies." (`view.tsx:132`); agentic-workflows "This revision declares no agentic workflows." (`view.tsx:61`); api "This revision exports no declarations." / "Neither revision exports declarations." (`view.tsx:219-220`); database "No database entities in this extraction." (`view.tsx:165`); text-diff "No output was captured for this revision." (`view.tsx:359-360`); kit graph canvas "No entities to show" (`kit/src/react/graph-canvas/laid-out-graph.tsx:115`).

3.5 Hosts (Inspector, viewer, VS Code)
- Notices are a TypeScript copy of the CLI wording (`host/inspector/src/notices.ts:1-66`). They're shown by `host/core/src/ui/view/notices.tsx`, except in the viewer, which filters out anything with a path (`projection-status.tsx:80`).
- The summary bar is host-generated from renderer summary items, and the review sentence comes from `reviewSentence` ("No changes" / "N changes", `renderers/sdk/src/presentation/review.ts:9-13`). Neither mentions presence.
- Limitations appear only in the About panel (`host/core/src/ui/about.tsx`).

3.6 PNG output
- `cli/src/snapshot.rs:194-225` renders the host stage to PNG. Notices are returned beside the PNG (crop and unsettled notices are added at `:205-222`), not drawn in it. An image of #373's Before pane shows "No jobs" with no explanation.

3.7 Sweeps and ranking
- Each cell records `status`/`changes`/`counts` (`cli/src/sweep/run.rs:235-245`). `signal::tally` counts every non-failed cell as `judged` (`sweep/signal.rs:51-84`). An absent-on-both-sides cell counts as an unchanged judgment, pushing a projection toward Quiet ("never changed"). An absent→present cell counts as an ordinary change. The Inspector mirrors this logic (`host/inspector/src/sweep/stats.ts`).

3.8 CI step
- `action.yml:214-235` runs `packages/integrations/github-action/src/summary.mjs`/`comment.mjs`. `lib.mjs` copies batch `notices` into the artifact manifest (`lib.mjs:70-118`), renders counts like "3 changes in 2 steps: 2 added, 1 removed" (`:217-240`) and quotes notices as `> …` (`:242`). So the PR comment does say the workflow didn't exist (with a path). But the headline is still "N changes: N added", and snapshot images show the misleading empty state.

---

## 4. Design options

A. Document-level presence in the extraction, set by extractors through the SDK (recommended)
`presence: "absent"` on `extraction/v0` (optional; `"present"` is the default and is normalized away).
- Correctness: high. The extractor is the only component that knows its discovery rules, defaults, multiple anchors and globs (prisma discovery, tsconfig defaults, go patterns, tetragon globs plus helm). It can also say which inputs are the subject and which are auxiliary.
- Simplicity: a one-line change per built-in (`input_exists` → `subject_exists` on anchors) and a few lines in `finish`. Consumers read one field.
- Compatibility: additive within v0. Present extractions keep identical bytes and digests. Absent extractions get a new digest, which is fine because extraction caches are already keyed by CLI and extractor version. Older closed-object readers reject new absent extractions. That's the same trade-off already accepted for `missingInputs`, comparison `context` (`docs/contracts/comparisons.md` ~365-372) and generated values.

B. Runner-detected presence from declared subject inputs
`Descriptor` gains `subject: &["workflowPath"]` (and definitions get `extractor.subject` for custom extractors). The runner checks those paths before launching the extractor and synthesizes the absent extraction itself.
- Pros: works for custom extractors that don't use the helpers. Skips launching toolchains (dotnet, cargo, tsc, Spring boot) when the subject is absent. Consolidates `catalog::scope` and `per_file_input`. Enables rename following (§6).
- Cons: it's a second source of truth beside the extractor's own logic. It can't express discovery or defaults without a mini-language. It doesn't cover globs or multiple anchors cleanly. It's also wrong if the descriptor and code drift apart.
- Verdict: a later optimization layered on A (the runner produces an A-shaped extraction). It shouldn't be the source of truth.

C. Comparison-level classification only (heuristic, no schema change)
Derive absence from `missingInputs ≠ ∅ ∧ no items` when presenting.
- Pros: ships now. Old documents work.
- Cons: it's wrong when an auxiliary input is missing and the subject is empty (tetragon with zero policies and no `agentValuesPath`; azure with no changes and no `templateJsonPath`). It's blind to extractors that don't record missing inputs (agentic workflows, django, custom). And it bakes a heuristic into every consumer.
- Verdict: use it for Phase 0 and as the legacy fallback for documents without `presence`.

D. A root "subject" entity: rejected. It changes every existing digest. It shows as a spurious added/removed item. It's meaningless for `metrics`/`treemap`. It forces every renderer to special-case it.

E. Fail the extraction when the subject is absent: rejected. It contradicts #326 and the existing built-in behavior. Every PR that adds a workflow would fail.

F. Status in saved-document provenance (runner-written): rejected as the primary carrier. Extractors never write provenance (`docs/contracts/saved-documents.md:26`), provenance isn't part of the canonical bytes, and renderers don't receive it.

G. Comparison document field (`comparison.presence`): not needed. Comparators are pure functions over items, including custom comparator files. The transition is derivable from the two extractions every comparison document and `init` already carry.

---

## 5. Recommendation: concrete changes

5.1 Schema (`packages/schemas/src/typebox/extraction.ts`, regenerate `schemas/extraction/v0.json` and the reference docs)
```ts
presence: Type.Optional(
  Type.Union([Type.Literal('present'), Type.Literal('absent')], {
    description:
      "Whether what the projection describes exists at the examined revision. `absent`: it doesn't (for example a workflow the revision predates), so the extraction has no items and `missingInputs` names what is missing. Omitted, or `present`: it exists, though it may be empty. Part of the digest when `absent`.",
  }),
),
```
Absent example:
```json
{"protocolVersion": 0, "schema": "dag/v0", "presence": "absent",
 "entities": [], "relationships": [],
 "missingInputs": [".github/workflows/v2-router.yml"],
 "metadata": {"source": "GitHub Actions workflow declaration", "workflow": ".github/workflows/v2-router.yml"}}
```

5.2 Engine (`packages/engine`)
- `model/extraction.rs`: `presence: Presence { Present, Absent }`.
- `parse/extraction.rs:22-36`: allow `"presence"`. Parse it, and reject other values (`invalid-presence`).
- Validation:
  - `absent-with-items`: absent requires no entities and no relationships.
  - `absent-without-missing-input`: absent requires a nonempty `missingInputs`, so absence is always of something nameable and notices can name it.
- `parse/encode.rs:151`: emit `presence` only when absent, so present extractions keep byte-identical canonical form and digests. Update the canonical-bytes paragraph in `docs/contracts/extractions.md`.
- `volatility/rerun.rs:87`: a presence difference between reruns is non-determinism.
- Add an exported pure function `presence_change(before, after) -> {before, after, change: "added" | "removed" | "absent" | "present", inferred: bool}` (native and wasm). Legacy inference applies when `presence` is missing, `missingInputs` is nonempty and there are no items. Mark it `inferred: true` and remove it at v1.

5.3 Rust extractor SDK (`extractors/sdk/src/context.rs`)
```rust
/// Whether `relative`, an anchor of what the projection describes (a workflow, a manifest, a schema file), exists
/// at the examined revision. One that doesn't is recorded as a missing input; when every anchor checked is
/// missing, `finish` marks the extraction absent.
pub fn subject_exists(&self, relative: &str) -> Result<bool>;
/// The same for a glob anchor: whether it matches some file of the revision.
pub fn subject_matches(&self, pattern: &str, files: &[String]) -> Result<bool>;
```
`finish`: if at least one anchor was checked and none exists, set `presence: "absent"`. If the extractor still returned items, fail with "{extractor} found none of its subject ({…}) but returned items". `input_exists` stays for auxiliary inputs.

5.4 Node and Python helpers
- Node (`packages/sdk/src/extractor/request.ts`, `result.ts`; `cli/node/extractor.mjs`): `request.subjectExists(path)` and `request.subjectMatches(glob)`. `result()` accepts `presence` and fills it in (plus `missingInputs`) from the calls it recorded.
- Python (`cli/python/projections/__init__.py`): `request.subject_exists(path)` and `subject_matches(glob)`. `result(..., presence="absent")`.
- Extend `packages/schemas/fixtures/extractor-helpers.json` so both helpers stay identical.

5.5 Protocol docs
- `docs/contracts/extractions.md`: a new "Presence" section, and add `presence` to the field list and canonical bytes.
- `docs/contracts/extractors.md`: "When what the projection describes doesn't exist at the revision, emit an absent extraction (`presence: "absent"`, with the path in `missingInputs`). Don't fail, and don't emit a bare empty extraction."
- `docs/guides/first-extractor.md:196-207`, `packages/cli/templates/SKILL.md:466-490` and `docs/agents/create-projection.md:474-490`: show `subjectExists`/`subject_exists`.

5.6 Wording (CLI `artifact/comparison.rs` and Inspector `notices.ts`, pinned by one shared fixture)
- Added (before absent): "`.github/workflows/v2-router.yml` is new at `d0c4770e`: it doesn't exist at `2749e6e7`, so everything in it shows as added."
- Removed (after absent): "`.github/workflows/v2-router.yml` is removed at `d0c4770e`: it exists at `2749e6e7`, so everything in it shows as removed."
- Absent on both: unchanged ("… doesn't exist at A or B, so there is nothing of it to compare.").
- Present, with an auxiliary or partial input missing: unchanged ("`x` doesn't exist at A, so its contents show as added.").
- Single extraction, absent: "Projection `ci` has nothing to show at `2749e6e7`: `.github/workflows/v2-router.yml` doesn't exist there." (now keyed on `presence`, not on "no entities").
- `projections check`, absent at the checked revision: "`.github/workflows/v2-router.yml` doesn't exist at the working tree, so projection `ci` describes nothing. Fix `workflowPath` or remove the projection." (Auxiliary inputs keep today's message.)

5.7 Kit empty state and host presentation
- Props: `RendererProps.presence: {before?, after?: 'present' | 'absent', change?: 'added' | 'removed' | 'absent' | 'present', missing: string[]}`, computed once by `createModel` from `init` using the engine function. Non-kit renderers read `init.before.presence` directly.
- New component `AbsentDomain({noun, side, change, missing})`, beside `EmptyDomain` (`kit/src/react/components.tsx:347`). `noun` comes per renderer from `MountOptions.subjectNoun` (for example "workflow", "schema", "API", "policy set"). Proposed wording:
  - Before pane, change `added`: title "Workflow not added yet"; body "`v2-router.yml` doesn't exist at this revision. This change adds it."
  - After pane, change `removed`: title "Workflow removed"; body "`v2-router.yml` doesn't exist at this revision. This change removes it."
  - Both absent, or a single extraction: title "No workflow at this revision"; body "`v2-router.yml` doesn't exist at this revision."
  - Present but empty: the renderer's existing copy, which is now accurate ("No jobs / This revision of the workflow declares no jobs.").
  - Without a noun the titles fall back to "Not added yet", "Removed" and "Not in this revision". If the viewer's no-path rule (`page.tsx:20-23`) must also hold inside frames, the body drops the path ("What this projection reads doesn't exist at this revision. This change adds it.").
- Shell default: in held panes (`pane` set) and in extraction mode, the kit shell renders `AbsentDomain` for an absent side before calling the renderer component. Every kit renderer gets this without changes, and renderers can opt out through `MountOptions`. In transition and diff modes the renderer keeps animating every item in (or out), and the host adds a presence chip.
- Host: a stage chip or pane-label suffix, "Added in this change" or "Removed in this change". A summary-bar lead fact from `presenceSentence(change, noun)` ("Workflow added · 7 jobs"). The viewer shows presence as this structured UI rather than as a notice string, so the `mentionsPath` filter no longer hides it. Optionally, pane labels get visible "Base"/"Head" prefixes for #373's direction ask.
- PNG: comes for free, because snapshots render the host stage (`cli/src/snapshot.rs:194-225`).
- Sweeps: cells gain `presence: added | removed | absent`. `tally` stops counting cells absent on both sides as `judged`, and counts `added`/`removed` separately ("appeared on 1 change"), so a newly added subject isn't scored Quiet or Noisy. Mirror the change in `host/inspector/src/sweep/stats.ts`.
- CI summary and comment (`integrations/github-action/src/lib.mjs:217-245`): derive presence from the documents and lead with "Added in this pull request: 7 jobs" or "Removed in this pull request". The artifact schema doesn't change.

---

## 6. Renames (deferred, but shaped now)

Today a definition names one path, and the base definition applies to both sides (`docs/contracts/comparisons.md:381-388`). Renaming `ci.yml` to `build.yml` therefore shows head as absent ("everything removed"), or base as absent with `--definition head`. If the PR also edits the definition, a pairing notice appears as well.

The proposed design has four parts:
1. Descriptor subject declaration (option B): `subject: &["workflowPath"]`. This replaces the hard-coded `catalog::scope` and `per_file_input`.
2. Runner rename following: when a declared subject path is absent at one side, the runner asks Git for a rename of that path between the two revisions (`git diff --find-renames <base> <head> -- <path>`). It then reruns that side with the input remapped.
3. Record it in provenance, not the extraction. For example `provenance.inputs: {"workflowPath": {"declared": "ci.yml", "followed": "build.yml"}}`. The extraction stays `present`. Notice: "`ci.yml` moved to `build.yml` at `d0c4770e`."
4. Stable IDs make it work. Item IDs are already path-independent for github-actions-jobs (`job:<id>`, `src/lib.rs:100`), so a followed rename shows only real changes. Extractors whose IDs embed the anchor path would need the existing `previousIds`/`correspondence` mechanism.

Presence then stays binary. A future `"moved"` value isn't needed, because movement is a fact about the pair that the runner observes, not about one revision.

---

## 7. Migration plan

Phase 0: fix #373 without a schema change (user-visible; needs a changelog fragment)
- Kit: compute presence with the legacy inference, add `AbsentDomain`, and add the shell default for held panes and extraction mode. Give github-actions `subjectNoun: 'workflow'`.
- Viewer: show presence as a chip or banner that isn't subject to `mentionsPath`.
- CLI and Inspector notices: the new added/removed wording (shared fixture).
- Tests:
  - A github-actions renderer fixture/story "workflow added" (before absent) and "removed".
  - `tools test packages/renderers/github-actions --browser chromium`.
  - `notices.test.mjs` and the Rust `artifact` notice tests.
  - An inspector test that the viewer shows presence.

Phase 1: contract
- Schema field and regeneration. Engine parse, validation, encode, rerun and `presence_change` (native and wasm). Docs.
- Tests in `engine/tests/validation.rs`:
  - The new error codes.
  - `"present"` normalizes away.
  - Golden digests of existing present fixtures are unchanged.
  - Absent and empty digests differ.
- SDK `subject_exists`/`subject_matches` and `finish`.
- Tests in `extractors/sdk/tests/source.rs`:
  - All anchors missing gives absent.
  - Some missing gives present with `missingInputs`.
  - An absent extraction that returned items is an error.
- Node and Python helpers, plus the `extractor-helpers.json` cases.

Phase 2: built-ins (mechanical; one PR is fine)
- Switch anchors to `subject_exists`. These are all the call sites in the §2 table: github-actions-jobs, cargo, rust/swift/go public API, swift-package, workspace-deps, nestjs, spring, dotnet-support, terraform-infrastructure, azure (anchors only), scip, the SDK `pre_exported_schema`, prisma, rails-routes, rails-schema, nuget, openrewrite, xcode, typescript-support, and tetragon's `paths` globs and helm chart.
- Auxiliary inputs keep `input_exists`: azure `templateJsonPath`, tetragon `agentValuesPath`/`kernelProfilesPath`, rails-schema inflections.
- Decisions to make in this phase (each a small, deliberate behavior change):
  - github-agentic-workflows: unmatched `paths` globs become `subject_matches`, so all unmatched means absent.
  - prisma discovery mode with no `.prisma` files: absent instead of an error?
  - django-schema: check that the settings module's file exists?
  - Leave repository-wide extractors untouched.
- Tests: extend the existing absent tests (`prisma-schema/tests/prisma.rs:403-433`, `tetragon-policies/tests/extractions.rs:328-353`, `workspace-dependencies/tests/managers.rs:252-269`, go-public-api `src/lib.rs:171-178`, `openrewrite-data-tables/tests/migration.rs:206`) to assert `presence`. Add a github-actions-jobs absent test and one auxiliary-missing-but-present test (tetragon).

Phase 3: consumers prefer `presence`
- CLI notices and `check`, kit and host, sweeps (`signal.rs` tests, mirrored in `stats.ts`), the action's `lib.mjs` summary test, and the PNG snapshot of an added workflow.
- Keep the inference only for documents without `presence`.
- End-to-end: a synthetic two-commit fixture repository (no workflow → workflow added) compared through `projections compare` and the viewer, asserting the Before pane, the notice and the summary.

Phase 4 (deferred): descriptor `subject` inputs, a runner short-circuit for `access: checkout` built-ins (no toolchain launch when the subject is absent), `extractor.subject` for custom definitions, and rename following (§6).

---

## 8. Open questions and risks
- Older readers: CLIs and viewers older than Phase 1 reject absent extractions (closed objects). This only affects artifacts produced by newer CLIs for absent sides. It's the same exposure `missingInputs` and comparison `context` had.
- Naming: I recommend `presence` because `subject` is already taken: `ViewSubject` in `host/core/src/model.ts:29`, `RendererSubject` in `host/core/src/registry.ts:73`, the artifact `subject`, and the "both subjects" wording in `RendererProps.diff`.
- The viewer's no-paths rule: it's intentional ("The viewer leaves such messages to the agent", `page.tsx:20-23`). Confirm with its owners whether a path inside the renderer's absent state is acceptable, or use the path-free variant.
- `projections check` semantics: should an absent auxiliary input still fail the check? Today it does, and this report keeps that behavior.
