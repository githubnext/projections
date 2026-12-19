# Extractor request and execution

Every extractor runs as a standalone process: it reads one JSON request from
stdin, writes one JSON extraction to stdout, and sends any diagnostics to
stderr.

```json
{
  "protocolVersion": 0,
  "projection": {"id": "dependencies", "definition": {}},
  "repository": {
    "mode": "in-place",
    "root": "/abs/path",
    "project": "packages/app",
    "revision": {"kind": "commit", "ref": "<sha>", "commit": "<sha>", "dirty": false},
    "checkout": "/abs/path"
  },
  "capabilities": {"trusted": true, "network": false}
}
```

Two optional fields extend the request when a projection uses generated values
or upstream extractors:

- `generations` points to the runner's generation store snapshot,
  `{"file": "/abs/path/generations.jsonl"}`—a read-only JSON Lines file of
  `{"path", "basis", "value"}` entries recording previously generated values for
  a declared path pattern and [basis digest](extractions.md#generated-values).
  An extractor that produces generated values should reuse any matching entry,
  while still working cleanly when `generations` is absent (such as on a first
  run or with `--regenerate`).
- `upstream` carries the normalized extractions of any built-in extractors
  listed in the definition's `extractor.upstream`, keyed by those names (for
  example, `{"crates": {"protocolVersion": 0, "schema": "graph/v0", …}}`).
  Before launching the command, the runner extracts each upstream from the same
  revision as `<id>.<name>` using the built-in's `inputs` and the definition's
  `execution.scope`, `timeoutMs`, `maxOutputBytes` and `maxEntities`. If any
  upstream fails, the projection fails before the command runs. Only command
  extractors can declare `upstream`, and only built-ins (1 to 8 of them) can
  serve as upstream, which rules out recursion. Because upstream payloads can
  exceed 2 MiB, the Rust SDK accepts requests up to 66 MiB (`MAX_REQUEST_BYTES`
  plus `MAX_UPSTREAM_BYTES`).

`repository.mode` tells the extractor how the runner is exposing the examined
revision (see [why](../design/local-execution.md)):

<!-- prettier-ignore -->
| Mode | `root` | The revision's files | When |
|---|---|---|---|
| `in-place` | The user's checkout | What Git lists there: tracked files and untracked ones it doesn't ignore | The working tree, and a commit that is the checkout's clean `HEAD` (when a trusted run's prepare steps are current in the working tree) |
| `materialized` | A temporary copy | Everything under `root` | A toolchain on another commit, a custom extractor declaring `access: files` on another commit, and container isolation |
| `git-objects` | Absent | The Git tree named by `repository.git` (`directory`, `tree`) | A built-in that declares `access: files`, on a commit |

Extractors read the examined revision from `repository.root`—or, when using the
SDK, through the context (`files`, `entry`, `read_source`), which handles every
mode transparently. **An extractor must behave correctly in place.** In
`in-place` mode, `root` is the user's live checkout and may contain ignored
files (installed dependencies, build artifacts, editor files) that are not part
of the revision. In a workspace or temporary copy, the environment's
[prepare steps](../runner/environments.md) may also have installed dependencies
and generated files under `root` before the extractor ran. List the revision's
files through the SDK or the helpers' `request.files()`, which read
`repository.files` (below) and handle every mode. Otherwise, read the list that
`repository.files.file` names; only for a request without one, list them the way
Git does (`git ls-files --cached --others --exclude-standard`) in `in-place` and
`workspace` mode, and walk `root` in `materialized` mode, whose copy has no
`.git`. Never write into `root` except to ignored scratch or build directories.

The process working directory is always the definition's project in the revision
that supplied the projection definition, so relative command paths in
`extractor.command` execute the definition's version of the extractor. During a
comparison, the definition's revision and the examined revision differ on at
least one side, so **never read the examined revision relative to the working
directory or the extractor's own location**—if you do, both sides read the same
revision and the comparison shows no change. Code or configuration files the
extractor needs from its own revision belong in `sources`, which come from the
definition's revision by design. `projections check` warns if an extractor reads
anything else beside itself.

`repository.project` names the definition's
[project](../runner/execution.md#nested-projects)—the directory holding
`.github/projections` or `.projections`—relative to `root` (and to the Git tree
in `git-objects` mode), using `/` separators. It is empty for the repository
root and something like `packages/app` for a nested project. Because every path
in a definition (`sources`, `extractor.command`, `inputs`) is project-relative,
read the project's files under `root` joined with `project` (such as
`path.join(root, project)` in Node) and report evidence paths relative to the
project too. Built-in extractors using the SDK see the project directly as their
root: `Context::root` returns the project directory, `Context::files` lists
files relative to it, and reads accept project-relative paths (with `../`
reaching outside the project where scope permits). `repository.scope` remains
repository-relative. It names the paths the scope's globs match in the examined
revision; when the scope has globs, `repository.declaredScope` holds it as
declared, globs and all, so a subject anchor a glob holds is checked as in scope
even at a revision where the glob matches nothing. The runner always includes
`project`; if absent, treat it as the repository root.

Submodules and other special Git entries are omitted from examined revisions,
matching `git archive`, and the runner logs any skipped paths in the saved
extraction's `limitations`.

`repository.buildOutputs` lists, repository-relative, the files under `root`
that the definition's
[`execution.buildOutputs`](../runner/execution.md#build-outputs) matched: build
output the revision doesn't track, which Git may ignore. It's present only when
the definition declares some, and never in `git-objects` mode. Treat these files
as part of the revision: the SDKs' file listings (`Context::files`,
`request.files()`) include them. An extractor that lists files with
`git ls-files` itself should add them.

`repository.files.file` names a read-only JSON file holding the examined
revision's own files: an array of repository-relative, `/`-separated paths in
byte order. They're what Git lists for the revision (a commit's tree; in the
working tree, tracked files and untracked ones Git doesn't ignore), and the
runner lists them before any prepare step runs, so installed dependencies and
generated files are never among them, and the list is the same whether the
revision is read in place, in a workspace or in a temporary copy. The SDKs'
`Context::files` and `request.files()` list these, with
`repository.buildOutputs`, within `repository.scope`. Files a prepare step left
under `root` stay there to read by path (a TypeScript program resolving
`node_modules`, for example), but they're not part of the revision; generated
files an extractor should treat as input reach it only as
[build outputs](../runner/execution.md#build-outputs). The runner gives
`repository.files` whenever the revision is on disk; it's absent in
`git-objects` mode, where the Git tree is the list.

`repository.checkout` points to where the repository's dependencies
(`node_modules`, a virtual environment) and toolchain configuration are
installed for the run—for a nested project, inside its `project` directory
there, which `Context::checkout` returns. In `in-place` mode it is `root`
itself; in `materialized` mode it points to the user's checkout when a temporary
copy borrows its installed dependencies so one installation can analyze every
compared revision, just like a toolchain on `PATH`. A copy that borrows them
links the user's installed packages into it, beside its files (a workspace
package to the copy's own source), so Node resolves an extractor's imports, and
those of the project's modules it loads from `root`, as it would in place. Treat
it as read-only: extractors must not write to it. Container isolation and
`git-objects` mode omit `repository.checkout`.

A built-in extractor that only reads files through the SDK declares
`access: files` in its descriptor. The runner can then serve it directly from
Git objects, where `Context::root` is unavailable (calling it panics and names
the extractor). All other extractors use `access: checkout`. A custom
extractor's definition can declare `extractor.access: "files"` too: it then runs
in place or in a temporary copy of another commit, never in a workspace, and
nothing prepares it, so `repository.checkout` is absent. The copy still links
the user's installed packages for the extractor's own imports.

**Breaking changes in v0** (before any public deployment): `repository.mode` is
now required; `repository.root` is omitted in `git-objects` mode; the working
tree and a clean `HEAD` are no longer copied, meaning `root` can be the user's
checkout with ignored files present; `repository.checkout` now indicates where
dependencies are installed for the run rather than always pointing to the user's
checkout; saved extractions add an optional `provenance.execution` block
(covered in the saved documents contract); definitions add
`execution.determinism` and `execution.scope`; built-in extractor descriptors
add `access` and `determinism`; and requests add `repository.project`.
Definition paths are now relative to the definition's project rather than the
repository root, extractors run from the project directory, and built-in
extractors see the project as their root (unchanged for root-level definitions,
which was the only option before nested projects).

## Process

The runner gives the extractor process a minimal, explicit environment:

| Variable                                          | Value                                                                 |
| ------------------------------------------------- | --------------------------------------------------------------------- |
| `LANG`, `LC_ALL`                                  | `C.UTF-8`                                                             |
| `TZ`                                              | `UTC`                                                                 |
| `PATH`, `SystemRoot` (Windows)                    | The runner's own                                                      |
| Each name in `execution.environment`              | The runner's own, when set                                            |
| `PYTHONPATH` (custom extractors)                  | See below                                                             |
| `GIT_EXEC_PATH`, `GIT_TEMPLATE_DIR`               | The runner's own, only for a built-in that reads Git objects          |
| `TMPDIR`, `TMP`, `TEMP`                           | A private directory the runner removes when the extractor ends        |
| `GOCACHE`                                         | Projections' own Go build cache, replacing a granted value            |
| `CARGO_TARGET_DIR`                                | A Cargo target directory Projections keeps, replacing a granted value |
| `PROJECTIONS_EXTRACTOR_CACHE` (custom extractors) | The projection's own cache directory, as `cache.directory`            |

Each extractor run gets a new temporary directory inside the one granted by
`execution.environment`, or the system temp directory if none is granted. The
runner removes it when the extractor finishes or is killed (including on timeout
or cancellation), so interrupted build tools leave nothing behind. If the runner
itself is killed, the next run removes the directory. Containerized runs keep
the container's `/tmp`. The Rust extractor SDK passes `TMPDIR`, `TMP` and `TEMP`
on to every tool an extractor runs, so a built-in's tools use the directory too.

`GOCACHE` and `GOMODCACHE` name the Go build and module caches Projections keeps
in its per-user cache and trims to size budgets, so the Go toolchain an
extractor runs never grows the user's own `~/.cache/go-build` or `~/go/pkg/mod`
(see [toolchain caches](../runner/caches.md#toolchain-caches)).
`PROJECTIONS_TOOLCHAIN_CACHES` lists, comma-separated, the variables the runner
set this way. `GOCACHE` replaces a value the definition grants; a `GOMODCACHE`
the definition grants and the user set wins and isn't listed. Every extractor
gets them whether or not it runs Go, and the Rust extractor SDK passes them on
to every tool. Containerized runs don't get them.

`CARGO_TARGET_DIR` names a Cargo target directory Projections keeps for the
projection and the places the extractor builds from (the examined revision's
directory and the program's) when both outlast the extraction, in place or in a
workspace, and is listed in `PROJECTIONS_TOOLCHAIN_CACHES`; for a temporary copy
it names a private directory in its temporary directory, removed when it ends,
and isn't listed. Cargo takes a workspace's crates as fresh by their files'
modification times, so a target directory shared by two checkouts could give one
the other's build (see
[toolchain caches](../runner/caches.md#toolchain-caches)). It replaces a value
the definition grants, and a granted `CARGO_BUILD_BUILD_DIR` is removed, so
Cargo's intermediate files follow its target directory.

A custom extractor also gets `cache.directory` in its request, the same
directory as `PROJECTIONS_EXTRACTOR_CACHE`: its projection's own, kept across
runs and revisions and trimmed to a budget, for what it builds and downloads
(see [extractor caches](../runner/caches.md#extractor-caches)). It's never for
extractions: an extraction must not depend on what the directory holds, and
nothing in it is part of the extraction cache's key or the definition digest. It
replaces a value the definition grants. Built-in extractors and containerized
runs don't get it.

Nothing else is inherited—no `HOME`, tokens, proxies, or loader hooks unless the
definition explicitly lists them (aside from the runner's own preload for
`node`, described below). Keep in mind that `execution.environment` is an
allowlist for hygiene, not a security sandbox or execution grant.

For custom extractors, `PYTHONPATH` starts with the directory of the bundled
`projections` Python module, followed by the runner's own `PYTHONPATH` if
`execution.environment` includes it. The runner unpacks this module into its
per-user cache so a Python extractor can read requests and emit extractions
without hand-writing JSON or installing packages:
`from projections import request, result`, then
`result(entities=..., relationships=...)` (see
[first extractor](../guides/first-extractor.md#1-write-the-program)). You can
run `projections __python-path` to print that directory when testing an
extractor manually. Built-in extractors do not receive it, and the underlying
protocol remains plain JSON over stdin and stdout so any language works
directly.

Custom extractors whose program is the bare name `node` get the same helpers for
JavaScript and TypeScript. Before the command's own arguments, the runner
prepends `--require` pointing to a preload script unpacked into its cache (and
when the command enables Node's permission model with `--permission`, grants
read access to that directory; before Node 22.15 the hook also requires
`--allow-worker`, otherwise the import resolves normally). The preload registers
a resolve hook for a single specifier, `@githubnext/projections-sdk/extractor`,
loading the module bundled with the runner ahead of any installed copy while
leaving every other import untouched. Because ES modules don't search
`NODE_PATH`, extractors in `.mjs`, `.js`, or `.ts` can import
`{request, result}` without installing anything. Installing
`@githubnext/projections-sdk` adds its TypeScript types and lets other runners
such as `npx tsx` import it. Run `projections __node-require` to print the
preload script's path when running an extractor by hand. Both the Python and
Node modules share the same behavior and error messages, enforced by
`packages/schemas/fixtures/sdk/protocol.json`. The
[Go extractor SDK](../../packages/extractors/sdk-go/README.md), a Go module an
extractor depends on rather than one the runner injects, runs the same cases.

When a command starts with the bare program name `python3` or `python`, the
runner resolves this machine's Python 3 regardless of how the launcher is named:
it tries the name as written, then the other name, and finally the Windows
`py -3` launcher, running the first one that reports Python 3. That way
`["python3", "extract.py"]` works on macOS, Linux, and Windows machines that
only have `python` or `py`, while skipping a `python` that points to Python 2.
Any other program—including an explicit path like `.venv/bin/python`—runs as
written, and commands inside a container (`--isolation container`) always run as
written.

Extractors may spawn child tools such as a language compiler. Those children
remain under the extractor's supervision—a single process group on Unix or a Job
Object on Windows—so the runner can terminate the whole tree cleanly when the
extractor exits, fails, times out, or is cancelled. Do not detach child
processes (for example with `setsid`). The timeout covers both the extractor and
every tool it invokes. Pass child tools only the environment they need, and
forward any diagnostic output you want surfaced to the extractor's stderr.

The runner executes argv directly without a shell, and historical extractions
always run against the exact selected Git revision. The default timeout is 30
seconds (up to a maximum of an hour, 3600000 ms). Stdout, the extraction, is
capped at 64 MiB and the extraction at 50,000 entities by default; a definition
raises them with `execution.maxOutputBytes` (up to 128 MiB) and
`execution.maxEntities` (up to 250,000), and an extraction over either fails
with an error naming the setting and the value it needs. A tool run through the
Rust SDK (`Context::run`, `execute`, `run`) is held to the same
`execution.maxOutputBytes` on its stdout, and one over it fails with that
advice. Stderr is never a failure, however long: the runner keeps its last 1 MiB
for diagnostics and writes all of it to a log in the per-user cache (`logs/`,
the latest 32 runs), which the error names. On timeout, cancellation, missing
tools, invalid output, or partial extraction, fail explicitly with a nonzero
exit status and a clear message on stderr—never recover by emitting a
valid-looking empty extraction.

## Failures and warnings

An extractor knows which of its tool's diagnostics is the failure; TypeScript,
Roslyn and Go each nest or repeat theirs differently. So rather than leave the
runner to pick a line of stderr, an extractor that understood why it failed
reports it: it writes one failure report to stdout, where nothing else is
written when it fails, and exits nonzero.

```json
{"protocolVersion": 0,
 "failure": {"summary": "TypeScript reported 3 errors in the sources the public API reads",
             "first": {"message": "Object literal may only specify known properties …",
                       "path": "src/plugins/build.ts", "line": 924, "code": "TS2353"}},
 "warnings": [{"message": "Slow to read"}]}
```

`summary` says what went wrong in one line, in the extractor's own words, and
`first` is the first error it found: a `message` and, where known, its `path`
(relative to the project, `/`-separated), `line` and `column` (from 1) and the
tool's `code`. Write the whole explanation to stderr as before; the runner keeps
it in the run's log.

A failure is said two ways. Where others read it (a batch, a CI artifact's
manifest, a pull request comment, a job summary, annotations, SARIF), the
runner's diagnostic is its envelope: the summary, the first error's location and
code, and where the rest is
(`… First: src/plugins/build.ts:924 TS2353. What the tool said is in the run's log.`),
never `first.message` or a line of stderr. A summary past 500 characters is cut
there, never the location, the code or the reference to the run's log. A tool's
message can quote whatever the tool read, a credential in a connection string or
a value a running application took from its configuration, so it stays in the
run's log: the terminal, or the CI job's log, where a batch writes each failure
in full, URL credentials removed: its reason, then what its process wrote to
stderr (its start and end when it is long), so a diagnosis an extractor only
printed is there too. In a GitHub Actions job, workflow commands are stopped
around it, so no line of it becomes an annotation. So write `summary` yourself,
from your own vocabulary, and never put a tool's or an application's text in it;
that text belongs in `first.message` or on stderr. Both forms add what only the
runner knows: what the run borrowed, such as the working tree's installed
packages for a commit whose lockfiles differ, and, where it applies, every
workspace strategy that can hold the commit.

An extractor that doesn't report one is said, where others read it, by how it
exited (`python3 exited with exit status: 1`), with a note that its stderr is in
the run's log, linked to the run in GitHub Actions. **If you write a custom
extractor and want a pull request or a CI artifact to say why it failed, report
the failure with `fail` and a summary a person can act on, in your own words**
(`fail("No flags file at config/flags.yaml: add one or set inputs.path")`);
whatever you only print to stderr stays in the run's log. Put a tool's or an
application's own text in `first.message`, never in the summary. The run's log
names its stderr's line that says why: its first error line, else the first line
naming a file and line with a message (`src/a.ts:3: …`,
`App.cs(12,7): error CS0103: …`, never a warning), never just the last line when
one names a file. The Rust SDK's `main` writes a failure report for every error,
not only `fail`'s: one that isn't is reported by its own messages, where a tool
that failed says only that it failed.

A warning is something about the revision that doesn't fail the extraction, such
as errors in files outside what it reads. It is a diagnostic like `first`,
written beside the extraction as one of its `warnings` (at most 20). The runner
takes them off before it reads the extraction and records each among the saved
extraction's limitations (`The extractor warned: …`). The SDKs do all of this:
`warn()` and `fail()` in TypeScript and Python (`fail()` writes the report and
exits), `Context::warn` and `fail` in Rust and `Request.Warn` and `Fail` in Go
(returned as the error, which `main`/`Main` writes as the report).

The protocol reserves the top-level names `failure` and `warnings` in what an
extractor writes: neither is a field of an extraction in any schema, and the
Engine rejects an extraction that has one, so a schema's own warnings or
failures go in `metadata` or an item's `data`. The runner parses the extractor's
stdout as JSON once, takes these from the parsed top-level object (whatever way
the key is spelled, `"warn\u0069ngs"` included), and gives the Engine the rest
as the extraction. A `failure` in the output of an extractor that exited
successfully is an error.

### Reading apart

An extractor whose input is too large to read at once can ask to be run again
reading it in parts: it fails with a report whose `first.code` is `retry-apart`.
The runner then runs it once more, with `PROJECTIONS_READ_APART=1` in its
environment and a fresh timeout of the same size (`execution.timeoutMs`), since
the first run spent its time finding it couldn't. Run so, it reads its parts one
at a time and announces each it begins on stderr (`Reading apart: <part>`), so a
run that still runs out of time says which part it was reading. A grouped
`typescript-public-api` whose packages run out of memory read together does
this. The Rust SDK's `apart` module has `retry_apart`, `reading_apart` and
`announce_part`.

## An absent subject

If what the projection describes doesn't exist at the revision, emit an absent
extraction instead of failing or returning a bare empty one. Examples: a
workflow the revision predates, or a manifest it removed. An absent extraction
has `presence: "absent"`, no items, and the missing path in `missingInputs` (see
[presence](extractions.md#presence)). A pull request that adds the subject then
compares an absent base with a present head and shows it as added.

The helpers do this for you. Check each anchor of the subject, meaning a path or
glob that names it, with `subject_exists`/`subject_matches` in the Rust SDK,
`request.subjectExists()`/`request.subjectMatches()` in Node, or
`request.subject_exists()`/`request.subject_matches()` in Python, or
`request.SubjectExists`/`request.SubjectMatches` in Go. Each one records a
missing anchor in `missingInputs`. At the end, the extraction is `absent` when
no anchor checked exists and `present` otherwise. An extractor that finds none
of its subject but still returns items fails with a message naming the anchors.
A path, or a glob without a wildcard, outside the definition's declared scope is
an error, not a missing anchor, since the revision's files there aren't listed.
The SDKs check it against the scope as declared (`repository.declaredScope`),
with its globs matched as the runner matches them, so an anchor a scope glob
holds is absent at a revision without it. A glob with a wildcard is matched
within the scope: the runner expands the scope's own globs against each
revision, so a glob whose files a revision lacks no longer appears in its scope,
and the subject is absent there. Check auxiliary inputs, whose absence leaves
the subject in place, with Rust's `input_exists` instead; they never affect
`presence`. An extractor that checks no anchor reports no `presence` unless it
sets it itself, and hosts read an unreported presence as unknown.

## SDK consistency

Projections has an extractor SDK per language: TypeScript
(`@githubnext/projections-sdk/extractor`), Python (the `projections` module the
runner provides), Rust (`projections-extractor-sdk`) and Go
(`packages/extractors/sdk-go`), and expects more. They differ only where a
language's idioms require it, so an extractor reads the same in each. Names
follow TypeScript's, in each language's case: Python and Rust use snake_case,
and Go's exported names are capitalized. Messages use the same words, the SDK
contract's shared messages, and every SDK runs the same cases
([conformance](#conformance)). Each adds the inputs it records as missing to
those an extractor gives, as one set in byte order, and leaves a `missingInputs`
that isn't an array of strings for the runner to report.

Swift has no extractor SDK yet. Its `projections init` starter speaks the
protocol directly: it decodes the request and encodes the extraction with
Foundation, and lists the revision's files as `Request.files()` does.

Each shared concept has a name in every SDK. A `—` cell is a deliberate gap and
says why. This table is also the checklist for a new SDK, and
`packages/cli/test/extractor-sdks.test.mjs` fails when an SDK doesn't declare a
name the table gives it, a cell is empty, or an SDK column has no sources to
check. It is generated, with each SDK's shared constants and messages, from the
SDK contract
([`contract.json`](../../packages/schemas/fixtures/sdk/contract.json), written
from `packages/schemas/src/sdk.ts`) by `tools/sdkgen`, so edit the contract
rather than the table:

<!-- generated: sdk-concepts -->
<!-- prettier-ignore -->
| Concept | TypeScript | Python | Rust | Go | C# |
|---|---|---|---|---|---|
| Read the request | `readRequest()`, `request` | `read_request()`, `request` | `Context::read` | `ReadRequest` | `Request.ReadStdin()`, `Request.Read()` |
| The project's directory | `Request.root` | `Request.root` | `Context::root` | `Request.Root` | `Request.Root` |
| The repository's root | `Request.repositoryRoot` | `Request.repository_root` | `Context::repository_root` | `Request.RepositoryRoot` | `Request.RepositoryRoot` |
| The project | `Request.project` | `Request.project` | `Context::project` | `Request.Project` | `Request.Project` |
| The revision's files | `Request.files()` | `Request.files()` | `Context::files` | `Request.Files` | `Request.Files()` |
| The definition | `Request.definition` | `Request.definition` | `Context::definition` | `Request.Definition` | `Request.Definition` |
| Its inputs | `Request.inputs` | `Request.inputs` | `input` | `Request.Inputs`, `Request.DecodeInputs` | `Request.Inputs` |
| Installed dependencies | `Request.checkout` | `Request.checkout` | `Context::checkout` | `Request.Checkout` | `Request.Checkout` |
| The extractor's cache | `Request.cacheDirectory` | `Request.cache_directory` | `Context::cache_directory` | `Request.CacheDirectory` | `Request.CacheDirectory` |
| Trust | `Request.trusted` | `Request.trusted` | `Context::trusted` | `Request.Trusted` | `Request.Trusted` |
| Upstream extractions | `Request.upstream` | `Request.upstream` | `Context::upstream` | `Request.Upstream` | `Request.UpstreamExtractions` |
| A subject anchor, a path | `Request.subjectExists()` | `Request.subject_exists()` | `Context::subject_exists` | `Request.SubjectExists` | `Request.SubjectExists()` |
| A subject anchor, a glob | `Request.subjectMatches()` | `Request.subject_matches()` | `Context::subject_matches` | `Request.SubjectMatches` | `Request.SubjectMatches()` |
| Report the subject's presence | `extraction()` | `extraction()` | `Context::finish` | `Request.Finish` | `Request.Finish()` |
| The extraction, checked and sorted | `extraction()` | `extraction()` | `extraction`, `normalize_extraction` | `Extraction`, `Normalize` | `Request.Finish()` |
| Write it, once | `result()` | `result()` | `main` | `Result`, `Write` | `Request.Write()` |
| Run the extractor process | — a script reads `request` and calls `result()` | — a script reads `request` and calls `result()` | `main`, `serve` | `Main` | `Extractor.Main()`, `Extractor.MainAsync()` |
| The protocol's version | `PROTOCOL_VERSION` | `PROTOCOL_VERSION` | `PROTOCOL_VERSION` | `ProtocolVersion` | `ProtocolVersion` |
| The default schema | `DEFAULT_SCHEMA` | `DEFAULT_SCHEMA` | `DEFAULT_SCHEMA` | `DefaultSchema` | `DefaultSchema` |
| A generated value's basis | `basis()` | — not yet: the module has no generated-value helpers | `Basis` | `NewBasis` | `Basis.Of()` |
| Its digest | `basisDigest()` | — not yet | `basis_digest` | `BasisDigest` | `Basis.Digest()` |
| The generation store | `generations()` | — not yet | `Context::generations` | `LoadGenerations` | `Generations.Read()` |
| Reuse or generate a value | `Generations.generate` | — not yet | `Generations::generate` | `Generate` | `Generations.Generate()` |
| Canonical JSON | `canonicalJson()` | `canonical_json()` | `canonical_json` | `CanonicalJSON` | `CanonicalJson.Write()` |
| The basis limits | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` | — not yet | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` | `MaxBasisParts`, `MaxBasisPartBytes` | `MaxBasisParts`, `MaxBasisPartBytes` |
| Compose a pipeline of stages | `Pipeline` | — not yet | `pipeline::Pipeline` | `pipeline.Pipeline` | `Pipeline` |
| Check an extension preserves the built-in's items | `compose()` | — not yet | `testing::compose` | `pipeline.Preserve` | `Preservation.Compose()` |
| Report a warning | `warn()` | `warn()` | `Context::warn` | `Request.Warn` | `Request.Warn()` |
| A located message | `Diagnostic` | — a dict with its fields, or a string for a message alone | `Diagnostic` | `Diagnostic` | `Diagnostic` |
| The most warnings kept | `MAX_WARNINGS` | `MAX_WARNINGS` | `MAX_WARNINGS` | `MaxWarnings` | `MaxWarnings` |
| Report a failure | `fail()` | `fail()` | `fail` | `Fail` | `Extractor.Fail()` |
| The failure, as an error | — `fail()` writes it and exits | — `fail()` writes it and exits | `Failed` | `Failed` | `ExtractorFailedException` |
| Estimate tokens, with the definition's estimator | `Request.estimateTokens()` | `Request.estimate_tokens()` | `Context::estimate_tokens` | `Request.EstimateTokens` | `Request.EstimateTokens()` |
| Estimate tokens, with a named estimator | `estimateTokens()` | `estimate_tokens()` | `estimate_tokens` | `EstimateTokens` | `Tokens.Estimate()` |
| The token estimator versions | `TOKEN_ESTIMATORS` | `TOKEN_ESTIMATORS` | `token_estimators` | `TokenEstimators` | `Tokens.Estimators` |

<!-- end generated: sdk-concepts -->

Where a name differs beyond case, the language requires it. In Go, `NewBasis`,
`LoadGenerations` and `Normalize` avoid colliding with the `Basis` type, the
`Request.Generations` field and the `Extraction` type (`Normalize` is Rust's
`normalize_extraction`). Rust's and Go's failure is `Failed` because Rust's
`Failure` is a tool that failed; both return it as an error, where a script's
`fail()` exits. `Generate` is a function because Go methods can't take type
parameters. `Request.Finish` (Rust's `Context::finish`) is a separate step
because Go keeps the subject checks on the request rather than in package state;
`Main` applies it. C# follows Go's split (`Request.Finish`, `Request.Write`,
`Extractor.Main`); its `Extractor.Fail` returns the `ExtractorFailedException`
an extractor throws, and `Request.UpstreamExtractions` is empty where the
protocol's `Request.Upstream` is absent. A new SDK adds a column to the
contract, a file to `.sdks/` and a conformance driver. Rust's token helpers are
the reference estimator's own
([`projections-tokens`](../../packages/tokens/README.md)); the others port it,
with every version's weight table, and must give its answers exactly.

## Conformance

One suite holds every SDK to the contract. Its cases are shared, in
`packages/schemas/fixtures/sdk/`, and grouped in families, and its families in
tiers ([`contract.json`](../../packages/schemas/fixtures/sdk/contract.json)
lists both):

<!-- generated: sdk-tiers -->
<!-- prettier-ignore -->
| Tier | Families |
|---|---|
| `core` (required) | `protocol`, `scope-globs`, `round-trip`, `contract` |
| `paths-and-processes` | — none yet |
| `generated-values` | — none yet |
| `tokens` | `tokens` |
| `pipeline` | `composition`, `preservation` |
| `redaction` | — none yet |

<!-- end generated: sdk-tiers -->

- **`protocol`**: a request (or text) and a revision. A case reads the request,
  then answers accessors, checks the subject's anchors, reports warnings and
  fails or writes an extraction, and expects the values, the failure report or
  the shared message.
- **`scope-globs`**: protocol cases whose request declares its scope with globs
  (`repository.declaredScope`), checking subject anchors against them.
  `packages/cli/src/runtime/scope/corpus.rs` generates them from the runner's
  own glob matcher, so each SDK's port of it gives the runner's answers.
- **`round-trip`**: a request or an extraction that uses every property. The SDK
  decodes it into its types and encodes it, unchanged.
- **`contract`**: each of the contract's constants, by name. The SDK answers the
  value it uses.
- **`tokens`**: the token estimator's cases
  ([`token-estimates.json`](../../packages/schemas/fixtures/token-estimates.json)).

Each SDK declares itself in `.sdks/<language>.yaml`: its packages, its
conformance driver, and the tiers it implements. `core` is always required, and
an SDK ships once it passes `core`. A driver is a small program that reads one
case on stdin, `{"family": "protocol", "case": {…}}`, and writes `{"value": …}`
or `{"error": "…"}` on stdout. The runner,
`npm run tools -- test sdk-conformance`, builds each driver, runs every case of
the families of the tiers the SDK declares, and compares the answers with what
each case expects. Before it runs a `protocol` case, it writes the case's files
to a fresh directory, which then replaces the root the request names.

An explicit `--filter` selects cases by a substring of their ID. At least one
case must match across the selected SDKs after accounting for tiers and gaps. An
individual SDK may run zero cases if another SDK matches.

A case an SDK doesn't run is a gap, declared with its reason in
[`gaps.json`](../../packages/schemas/fixtures/sdk/gaps.json): a value its types
rule out (Go's `Extraction.Entities` is a slice), or behavior it leaves to the
Engine. A gap for a case that no longer exists fails, and the file's `ceiling`
is the number of gaps. A gap can only be removed: the runner compares the gaps
with the base revision's (the branch a pull request targets), and a gap for a
case an SDK ran there fails. Only a new case, family, tier or SDK may come with
gaps.

## Built-in extractors

Built-in extractors use the exact same interface as custom ones. Each runs as
its own process, `projections __extract <id>`, reading the same stdin request
and writing one extraction to stdout under identical supervision, environment,
limits, trust gating, and provenance. A definition can invoke a built-in either
way: with the same binary, `"extractor": "repository-map"` and
`"extractor": {"command": ["projections", "__extract", "repository-map"]}` yield
the same extraction. The only difference is trust: a custom command is always
repository code and requires `--trust`, whereas a built-in that runs no external
tools or repository code does not, because its code ships inside the CLI
executable itself.
