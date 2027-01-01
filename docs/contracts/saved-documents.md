# Saved extractions and CI artifacts

## Saved extractions

When the runner persists an extraction to disk or an artifact, it wraps the raw
extraction in a saved document with `format: "projections.extraction"` and
`version: 0`:

```json
{
  "format": "projections.extraction", "version": 0,
  "projection": {"id": "...", "title": "...", "renderer": "graph"},
  "extraction": {},
  "provenance": {
    "revision": {"kind": "commit", "ref": "<sha>", "commit": "<sha>", "dirty": false},
    "extractor": {"id": "...", "version": "...", "release": "0.4.0"},
    "definition": {}, "definitionDigest": "sha256:<hex>",
    "configuration": {"declared": ["rewrite.yml"], "files": [{"path": "rewrite.yml", "sha256": "<hex>"}]},
    "reproducibility": "local", "limitations": ["..."],
    "limitationEntries": [{"message": "...", "words": [{"id": "cli.isolation", "args": {"isolation": "none"}}]}],
    "toolchain": {},
    "execution": {"source": "local-git-objects", "fidelity": "exact", "tree": "<sha>"},
    "generated": {"values": 128, "reused": 126, "sources": ["local"]}
  },
  "digest": "<lowercase sha256 of canonical extraction bytes>"
}
```

Extractors never write provenance themselves—the runner attaches it. Provenance
captures the immutable revision, actual dirty state, extractor metadata,
definition and its digest, reproducibility class, and any limitations. A
built-in extractor's `extractor.version` is its identity version, which changes
whenever a release changes how it writes IDs (see
[structural rules](structural-rules.md#identity-versions)); a command extractor
is `unversioned`.

`limitationEntries` lists what the run left out or relied on, in order: each
limitation's English (`message`) and, where the CLI wrote it, its words
(`words`), a message of the CLI's catalog
([`packages/cli/messages/en.json`](../../packages/cli/messages/en.json)) with
its arguments, which hosts word in the viewer's language
([0119](../../.decisions/0119-producer-words-are-a-catalog-beside-it.md)). A
warning the extractor reported is the message `cli.extractor-warned`, whose
`warning` argument is the extractor's own words. `limitations` says the same
limitations in English alone. It is deprecated for `limitationEntries`
([0093](../../.decisions/0093-schema-field-replaced-in-three-steps.md)): the CLI
writes both, and a reader prefers the entries, reading `limitations` only in an
extraction saved before Projections recorded them. Read what a limitation says
from its words (its message ID and arguments), never from its English.

`revision` names exactly what was extracted. A `commit` revision is clean
(`dirty: false`) and its `ref` is its full commit, never a branch, tag or
`HEAD`, which could since have moved; a `working-tree` revision's `ref` is
`working-tree`, clean or dirty. The CLI and every viewer check these with the
engine's `validate-revision` operation and reject a saved extraction whose
revision breaks them.

An extraction the runner ran also records what produced it besides its
definition, so a [comparison](comparisons.md#attribution) can say when that
differs between its sides:

- `extractor.release`, for a built-in extractor, is the Projections release that
  ran it (its package version, so a development build records the release it was
  cut from). A command extractor has none: its code is under its definition's
  `sources`, which the definition digest covers.
- `configuration` holds the [configuration](definitions.md#configuration) globs
  that applied (`declared`, repository-relative and sorted: the definition's own
  and its built-in extractor's) and every file they matched at the revision
  (`files`, in byte order), each with the SHA-256 of its bytes, CRLF line
  endings read as LF so a checkout's line-ending conversion never reads as a
  change. A glob that matches nothing records nothing. Only regular files the
  revision tracks are recorded: not symbolic links (whose bytes would be their
  target's name, and which Windows checkouts leave out), not files a sparse
  checkout left out, and not build outputs, whose digests `execution` records. A
  cached extraction is recorded again when it's reused, and a CI extraction's
  record is taken again for the definition it's compared with.

Extractions saved before Projections recorded these have neither, and an
extraction supplied as extractor output (`--from`, `--before-extraction` with
`-p`) has neither either: what produced it is unknown, never taken for a
difference. Like every field added to a saved extraction within v0, these make
its documents unreadable to CLIs and viewers released before them, which reject
fields they don't know: read new CI artifacts with a CLI at least as new as the
Action that produced them. When the runner executes an extractor, it also
records `execution` to describe how that run happened:

- `source` records where the extraction came from (`local-in-place`,
  `local-git-objects`, `local-workspace`, `local-materialized`, or `ci` when
  supplied by a verified CI artifact).
- `fidelity` indicates how faithfully the revision was observed: `exact`,
  `approximate` (when a toolchain borrowed dependencies installed for different
  lockfiles), or `stale` (when the working tree changed while the extractor
  ran).
- Additional execution details include the `determinism` class, `environment`
  fingerprint (a hash of the Projections version, `PATH`, and granted
  environment values), UTC timestamp (`at`), examined Git `tree`, workspace
  `strategy`, `prepared` environment steps, and enforced `scope`.

An extraction sourced from a CI artifact carries
`ci: {repository, run, workflow?, authentication?}`. Just like a test result,
the run published by the repository's own CI serves as the commit's official
extraction even if a local rerun might differ. It is marked `official: true`
only when the run was authenticated—either via `authentication` set to
`download` (when `--remote` fetched it from a run GitHub's API confirmed as the
repository's own Projections workflow, never a fork's) or `attestation` (when an
imported artifact's attestation named such a run; see
[CI artifacts as a source](../runner/caches.md#ci-artifacts-as-a-source)). An
imported artifact with no authentication is marked `official: false`. Hosts
label extractions as _From CI_, _Imported_, _Local_, _Approximate_, or _Stale_,
and show the official run for a commit by default. Keep in mind that these
fields only describe how the writing CLI obtained the document—a saved
document's own claims prove nothing to a reader.

A working-tree extraction records its base commit alongside
`ref: "working-tree"`. If an extraction contains
[generated values](extractions.md#generated-values), provenance also includes
`generated`: the total count of concrete generated values (`values`), how many
matched an existing key and value in the generation store (`reused`), and which
stores supplied them (`sources`: `local`, or `ci` for values harvested from a CI
artifact). Never persist temporary root paths, credentials, or forwarded
environment values.

Claims inside saved documents never grant trust. CI publishes saved documents in
a single envelope format, the [CI artifact](#ci-artifacts).

## CI artifacts

The GitHub Action uploads an Actions artifact named `projections` with the
extractions of the one commit its run projected: `projections.artifact.json`
(`format: "projections.artifact"`, `version: 3`,
[schema](../../packages/schemas/schemas/artifact/v3.json)) at its root and one
saved document per projection at `projections/<id>.json`:

```json
{
  "format": "projections.artifact", "version": 3, "protocolVersion": 0,
  "producer": {"cli": "projections <version>", "action": "githubnext/projections@v0"},
  "repository": {"provider": "github", "id": 123, "owner": "octo-org", "name": "delivery"},
  "run": {"id": 456, "attempt": 1},
  "subject": {"kind": "pull-request", "number": 42, "base": "<sha>", "head": "<sha>", "revision": "<sha>"},
  "trust": false,
  "project": "app",
  "comparators": [{"path": "app/deps.comparator.yaml", "sha256": "<rules-hex>", "bytes": 341}],
  "runtimes": [],
  "renderers": [
    {"path": "app/.github/projections/dependencies/renderer", "status": "built", "inputs": "<hex>",
     "document": {"sha256": "<hex>", "bytes": 41311}, "notices": {"sha256": "<hex>", "bytes": 912},
     "manifest": {"format": "projections.renderer", "version": 0, "name": "dependencies", "title": "Dependencies", "handles": []}}
  ],
  "projections": [
    {"id": "dependencies", "status": "extracted", "path": "projections/dependencies.json", "sha256": "<hex>", "comparator": "app/deps.comparator.yaml", "renderer": "app/.github/projections/dependencies/renderer"},
    {"id": "test-api-usage", "status": "not-produced", "diagnostics": [{"severity": "error", "code": "BUILD_OUTPUTS_UNAVAILABLE", "path": "", "message": "..."}]},
    {"id": "flags", "status": "error", "title": "Feature flags", "diagnostics": [{"severity": "error", "code": "TRUST_REQUIRED", "path": "", "message": "..."}]}
  ]
}
```

A projection with [structural rules](structural-rules.md) also has its
verification document, at `verifications/<id>.json`, and its entry records it:
`"verification": {"path": "verifications/<id>.json", "sha256": "<hex>", "enforcement": "pass"}`,
or `{"enforcement": "fail", "diagnostics": [...]}` when its rules couldn't be
enforced.

For a custom comparator, `comparator` references a `comparators` entry by
resolved repository path, even in a nested project. For a nested project,
`project` records the repository-relative directory used in the definition
digest so an offline reader can reproduce it. The archive path is
`comparators/<sha256>.yaml`, derived only from the lowercase SHA-256 of the
original bytes, not the canonical rules digest. Store each distinct path in the
list once and each distinct byte sequence on disk once. The list is empty when
no custom files are used. Only regular files from the projected revision
qualify; an unreadable file fails its projection. Built-ins need no copy.

Since version 3, a projection with a custom renderer references a `renderers`
entry by resolved repository path (`.` at the root): its package (`{source}`) or
its bundle. An entry is `built`, with its output stored by the SHA-256 of its
bytes, each distinct file once: a self-contained `document` at
`renderers/<sha256>.html` (at most 8 MiB), its `notices` at
`notices/<sha256>.txt`, and the `manifest` a host reads, so a reader checks what
the renderer accepts and nests without loading code. Or it's `not-produced` (its
output wasn't in the job's checkout, and no build may run: no `build`, or no
trust) or `error` (its build failed, or its output is invalid), with
diagnostics. `inputs` is the SHA-256 of the renderer's sources at the projected
commit as Git object IDs, so a consumer tells that a pull request changed the
renderer. The producer packages what the job's checkout holds: the job's own
build wrote it, it's committed, or, with `trust: true`, the Action runs the
package's `build.command`. A renderer is code: a consumer draws one only from
the base branch's push run, and only when that run's `trust` is `true`
([pull request comments](../setup/pull-request-comments.md)). `runtimes` and a
build's `module`, `stylesheet` and `runtime` (`renderers/<sha256>.js` and
`.css`, `runtimes/<sha256>.js`) are reserved for renderers built against the
shared runtime; none are written yet. Version 2 readers reject version 3:
upgrade pinned readers before the producer.

Each kind of JSON document has its own directory, so no two documents share a
path whatever the projections' IDs, and every path's file name is an ID and
`.json`. Where each kind goes, and the limits below, are one contract
([`packages/schemas/src/artifact.ts`](../../packages/schemas/src/artifact.ts),
also generated as
[`fixtures/artifact-contract.json`](../../packages/schemas/fixtures/artifact-contract.json))
that the Action writes by and the CLI reads by. The Action refuses to write two
documents at one path, or at paths that differ only in case, which a
case-insensitive file system (macOS's, Windows') would keep as one file. A
reader checks that each entry's ID is a projection ID and that its document's
path is the one its manifest version's layout gives that ID.

For a push event, `subject` is
`{"kind": "push", "ref": "refs/heads/main", "revision": "<sha>"}`. A pull
request run's `subject` records the commit the job checked out, GitHub's merge
commit, as `revision`, with the pull request's `base` and `head` as the event
reported them, as in the example above. Each projection entry is either a saved
extraction of `revision` or a projection without a document:

- `extracted`:
  `{id, status, path, sha256, comparator?, notices?, verification?}`, the
  projected commit's saved extraction. `sha256` hashes the document file's
  bytes.
- `not-produced`: `{id, status, title?, diagnostics, notices?}`, a projection
  whose declared [build outputs](../runner/execution.md#build-outputs) weren't
  in the checkout because nothing in the job produced them (diagnostic
  `BUILD_OUTPUTS_UNAVAILABLE`, naming the globs). It doesn't fail the run.
- `error`: the same shape, a projection whose extractor failed, with bounded
  diagnostics.

CI artifacts hold no comparisons: the Action never compares. Consumers compare
saved extractions, joining the artifacts of the separate runs that projected
each side (see
[CI artifacts as a source](../runner/caches.md#ci-artifacts-as-a-source)), and
read a side's status from its manifest, so they can tell a side CI hasn't
produced yet from one that has changed. Values marked
[`volatile`](extractions.md#volatile-data) are compared within their tolerances,
so separately produced extractions of the same code don't differ by noise.

Earlier artifacts could also record a comparison (`subject` with `mergeBase` and
`definition`, and statuses `changed`, `unchanged`, `head-only` and `base-only`).
Version 0 of the schema no longer describes them, but consumers still accept
their documents: the CLI reads both sides of an older artifact's saved
comparison as extractions of those commits.

Version 0 of the manifest
([schema](../../packages/schemas/schemas/artifact/v0.json)), which earlier
Actions wrote, is the same but for where a verification went: beside its
extraction, at `projections/<id>.verification.json`. That path is also the
extraction of a projection whose ID ends in `.verification`, and is too long for
an ID of more than 87 characters, so version 1 gave verifications their own
directory. Readers still accept versions 0 and
[1](../../packages/schemas/schemas/artifact/v1.json). Neither carries comparator
files: read those at the corresponding repository revision. Upgrade pinned
readers before the producer; pre-v2 readers reject v2 manifests.

### Limits and profiles

How much an artifact may hold is a named profile: the most projections its
manifest lists, the most files, the largest manifest, the largest document of
each kind and, optionally, the largest total. The Action checks what it is about
to upload against its own profile, `writer`, which is everything the CLI imports
(`cliImport`): at most 60 projections, 181 files including the manifest, a 1 MiB
manifest, a 320 MiB extraction, a 32 MiB verification and a 1 MiB comparator per
projection. Each distinct comparator copy counts once toward `files` and
`totalBytes`. A destination that accepts less, a hosted view say, publishes its
own profile as JSON:

```json
{"projections": 60, "files": 64, "manifestBytes": 262144, "documentBytes": {"extraction": 8388608, "verification": 8388608}, "totalBytes": 25165824}
```

The Action's `artifact-profile` input names such a file. The artifact is then
checked against it too, before it is uploaded, and the step fails with what
exceeds which limit rather than publish an artifact the destination would
reject. A reader still enforces its own limits on what it reads.

A hosted view only accepts an artifact after GitHub independently verifies every
part of its identity:

- The artifact belongs to the latest successful run of the expected event for
  the exact head commit in the same repository, and that run's head repository
  is also the same repository—never a fork (since a fork's pull request runs the
  fork's own workflow files and could upload arbitrary content).
- The run executed the Projections workflow—a workflow file in the repository
  whose content on the default branch uses `githubnext/projections` (matching
  [`--remote`](../runner/caches.md#ci-artifacts-as-a-source), without its
  per-user `ciWorkflows`).
- The manifest matches that repository, run, pull request number, and head (or
  pushed) commit. For a pull request, `revision` is a merge commit whose second
  parent is `head`.
- Every file in the archive is listed in the manifest with a matching SHA-256,
  and no unlisted files are present.
- Each custom comparator reference resolves to a listed file of the stated
  length and digest. The base push run supplies the judge; the pull request's
  copy is for detecting edits and an explicitly requested head comparison.
- Every document passes the shared loader (which recomputes extraction digests)
  and describes the manifest's exact clean commit.

Any envelope mismatch—an invalid archive, a mismatched manifest repository, run
or subject, duplicate IDs or paths, or an unlisted file—rejects the entire
artifact. A per-document failure (a bad file SHA-256, loader error, or
mismatched commit) only marks that single projection as unverified, listing it
without its document while still displaying the rest. Projections recorded as
`not-produced` or `error` are listed with their status and diagnostics. Hosted
views never run extractors or code from a pull request; they draw a custom
renderer only from the base branch's push run, when it granted trust. They
authorize the signed-in user on every read.

When the Action's `snapshots` input is enabled, PNG snapshots are uploaded to a
separate artifact named `projections-snapshots` (`<artifact-name>-snapshots`),
never mixed into `projections` (which must contain only the files listed in its
manifest). Its `snapshots.json` (`format: "projections.snapshots"`,
`version: 1`) repeats the manifest's `subject` and lists each image as
`{"id", "colorMode": "light" | "dark", "path", "sha256", "notes"?}`, alongside
any `skipped` and `failed` projections. `notes` lists what the CLI noted while
drawing the image as `{"severity": "note" | "warning", "message"}`, such as a
warning that it scaled a wide projection down until its text may be too small to
read; the run shows each warning too. Snapshot artifacts are purely
informational; hosted views do not read them.
