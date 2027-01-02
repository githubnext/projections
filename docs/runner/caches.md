# Caches and stores

## Helper cache

Some built-in extractors rely on helper files that external interpreters need on
disk—specifically the Go helper source, the Django and TypeScript helpers, and
the slim .NET helper. The first time an extraction needs one, the CLI unpacks
its entire embedded helper set into a per-user cache directory:

| Platform             | Directory                                                      |
| -------------------- | -------------------------------------------------------------- |
| Linux and other Unix | `$XDG_CACHE_HOME/projections` (default `~/.cache/projections`) |
| macOS                | `~/Library/Caches/projections`                                 |
| Windows              | `%LOCALAPPDATA%\projections`                                   |

You can override this location with an absolute path in `PROJECTIONS_CACHE_DIR`.
Each unpacked set lives under `helpers/<version>-<digest>`, keyed by the CLI
version and the digest of every embedded file, so different CLI versions never
share or overwrite each other's helpers. Files are written to a private staging
directory and renamed into place atomically, so a helper directory is either
absent or complete.

Before every run, the CLI verifies that the directory contains the exact
embedded files—byte for byte by SHA-256—with no extra entries or symlinks. On
Unix, it also checks that the cache directories are owned by the current user
and writable only by them (shared, group-writable, or world-writable cache
directories are refused, and the error gives the `chmod` that fixes one).
Projections creates every cache directory with mode 700 whatever the umask.
Anything that fails verification is replaced from the embedded copy rather than
executed. Deleting the cache is always safe.

The Swift built-ins build their programs from the helpers with your Swift into
`swift-builds/<version>-<digest>-<toolchain>` beside `helpers`, one directory
for each CLI build and Swift toolchain, reused until either changes.
`projections cache prune` removes the builds of older CLI versions (and of other
builds of the same version) and keeps a newer CLI's. It keeps every toolchain's
build for the running CLI, because it can't tell a Swift you removed from one on
another `PATH`. It leaves them alone while another Projections process builds or
runs a Swift built-in.

## Extraction cache

Extractions are stored in the same per-user cache directory under
`extractions/<repository>/` (keyed by the repository's Git common directory) and
shared across every command, `serve --stdio`, and `mcp`. A cached extraction is
reused when every part of its key matches:

- the Projections build, by the version `projections --version` reports, so a
  development build (`0.4.1-dev.32a7fdf`) shares no entry with the release
  before it or with a build of another commit
- the extractor's identity version (`provenance.extractor.version`), so an
  extraction whose item IDs an extractor now writes differently is never reused
- the definition digest
- the examined revision's Git tree (either a commit's tree or the working tree's
  identity, described below)
- the definition revision's tree, when a custom program comes from another
  revision
- the access mode and container isolation setting
- for an `environmental` extraction, the hashed environment fingerprint (the
  Projections build's version, `PATH`, and the granted variables' values)
- for one that borrows the working tree's installed packages, the working tree's
  lockfiles and which of those that may pin what it reads differ from the
  commit's, so a commit whose lockfile differs never reuses another's `exact`
  extraction
- each program a built-in extractor runs from an absolute path its inputs name
  (`goHelperPath`, `terraformPath`, a command's program), by the file a launch
  starts (on Windows, `helper.exe` for `helper`): its size, modification time,
  file ID and change time (device, inode and status-change time on Unix; volume,
  file ID and change time on Windows). Replacing a prebuilt helper at the same
  path is a miss. A program found on `PATH` isn't identified this way; the
  [toolchain commands](environments.md) identify it

A `pure` extraction is keyed by the tree alone, besides the build, extractor and
definition. An entry that records another Projections version or extractor
identity version is never served, whatever its key. Several cases are never
cached: `observed` extractions, `stale` extractions, toolchain extractions of
the working tree (since they can depend on ignored files like installed
dependencies or generated code that the Git tree doesn't capture), and
extractions running a program from a relative path the examined tree doesn't
hold as a regular file (an ignored helper, or a tracked symlink to one), since
which file that is depends on where the extraction runs: your checkout, a fresh
copy, or a persistent workspace. Whenever a cached extraction is reused, it is
revalidated (schema, digest, and definition digest) and retains the provenance
of the run that originally produced it, including its timestamp.

To compute the working tree's identity without touching your index or refs, the
CLI seeds a temporary index from your real one and writes the tree that
`git add -A` would commit (`git write-tree`). Git only rehashes files whose stat
information changed, writing any new blobs to the object store just like
`git stash` does, where `git gc` later cleans them up.

A scope that [`projections check` verified](execution.md#scopes) keys
extractions by its Git objects only while the runner resolves scopes as it did
when `check` verified it. Each verification records that resolution, so one from
before a release changed how scopes resolve (or one recorded without it) no
longer counts: extractions key by the whole tree until `check` verifies the
scope again.

The extraction cache is capped at 512 MiB across all repositories (override with
`PROJECTIONS_EXTRACTION_CACHE_BYTES`) and evicts least-recently-used entries.
Pass `--no-cache` to bypass it; deleting it manually is always safe.

## Toolchain caches

A toolchain an extractor runs keeps what it builds and downloads in caches, and
a sweep builds a slightly different set of dependencies for every revision, and
downloads the versions each older revision required. So the toolchains
extractors run use caches Projections keeps under `toolchains/` in the same
per-user cache directory, never your own:

<!-- prettier-ignore -->
| Cache | Directory | Variable | Default budget | Budget variable | Configuration key |
|---|---|---|---|---|---|
| Go build cache | `toolchains/go-build` | `GOCACHE` | 2 GiB | `PROJECTIONS_GO_CACHE_BYTES` | `go` |
| Go module cache | `toolchains/go-modules` | `GOMODCACHE` | 4 GiB | `PROJECTIONS_GO_MODULES_BYTES` | `goModules` |
| Cargo target cache | `toolchains/cargo-target/<key>` | `CARGO_TARGET_DIR` | 8 GiB | `PROJECTIONS_CARGO_TARGET_BYTES` | `cargoTarget` |
| [Extractor cache](#extractor-caches) | `extractor-caches/<key>` | `PROJECTIONS_EXTRACTOR_CACHE` | 4 GiB | `PROJECTIONS_EXTRACTOR_CACHE_BYTES` | `extractor` |

Every extractor the runner starts on this machine gets the caches in their
variables, so `go-public-api`, a Go starter and any other extractor that runs
`go` build and download there rather than in `~/.cache/go-build` and
`~/go/pkg/mod`, and `cargo` builds there rather than in the checkout's
`target/`. The runner lists the variables it set in
`PROJECTIONS_TOOLCHAIN_CACHES` (`GOCACHE,GOMODCACHE,CARGO_TARGET_DIR`). The Go
caches are shared by every extraction and every sweep, and by every revision a
sweep extracts, so a repeat sweep stays warm.

Cargo's can't be shared that way. Go keys its build cache by the contents of
what it builds, but Cargo takes a workspace's own crates as fresh when their
files are older than its last build, and names them by their path within the
workspace. So a target directory two checkouts share can take one checkout's
build for the other's: build a temporary copy of another commit, then the
checkout in place, whose files are older, and Cargo runs the copy's binary. So
Cargo's target cache has a directory for each projection and the places it
builds from, the examined revision's directory and the program's, when both
outlast the extraction: the checkout in place, or a
[workspace](environments.md#environments-and-workspaces) Projections keeps. Each
directory is keyed by their paths and by what identifies each directory on its
file system, so a workspace removed and made again in the same place never
reuses the old one's builds. Within one, Cargo works as it does in your own
checkout: a file that changes is newer than the last build. An extraction of a
temporary copy gets a private target directory in its temporary directory
instead, removed when it ends, as the copy's own `target/` would be. Projections
never makes a target directory itself, so an extractor that doesn't build leaves
nothing behind. Because a directory belongs to one projection and its places,
two extractions that run at once only wait for each other's Cargo lock when they
extract the same revision. Cargo already keeps builds made with other
toolchains, dependency versions or features apart within a directory, so keying
by toolchain or lockfile would only rebuild what a directory already holds.
Cargo's registry and Git downloads stay in your `CARGO_HOME`, beside the
configuration and credentials that say where they come from: they are named by
version and checksum, safe to share, and Cargo removes those it hasn't used for
months itself.

The Go build cache and Cargo's target directories replace any `GOCACHE` or
`CARGO_TARGET_DIR` the definition grants: a target directory of yours would get
a copy's builds, which your own next `cargo build` could take as fresh. A
`CARGO_BUILD_BUILD_DIR` the definition grants is removed for the same reason, so
Cargo's intermediate files go where its target directory does (and where an
extractor's own `--target-dir` sends them). When the per-user cache can't hold
them, an extraction gets private ones in its temporary directory instead,
removed when it ends. A `GOMODCACHE` you set and the definition grants is yours:
Go uses it as it is, and Projections never trims it. Without one, and when the
per-user cache can't hold the module cache, Go uses your own module cache as
before. Containerized runs keep the container's own.

Before each run, the Go extractors give Projections' module cache what yours
(where `go env GOMODCACHE` puts it) already holds of the module versions the
module's `go.sum` (and, in a workspace, `go.work.sum` and each member's
`go.sum`) names: each version's `.info` and `.mod`, its `.zip` and `.ziphash`
when `go.sum` names the whole module, and the checksum database records Go
cached, where they are missing. Files Go only ever replaces whole (`.zip`,
`.mod`, `.info`) are hard-linked, or copied across file systems; those it
rewrites in place (`.ziphash`, checksum records) are copied, so it never writes
to yours. Go reads them from its module cache before asking anyone, so a module
you already downloaded and verified is never fetched or checked again, even
offline, and your cache is only read. A prebuilt Go helper (`goHelperPath`) gets
the same. When Go may switch toolchains (`GOTOOLCHAIN` other than `local`), the
toolchain `go.mod` asks for (its `toolchain` directive, else its `go` version)
is given too, if your cache holds it as Go downloaded it
(`golang.org/toolchain`). Nothing that decides which versions exist or how other
modules are fetched changes: `GOPROXY`, `GOPRIVATE`, `GONOPROXY`, `GONOSUMDB`,
`GOSUMDB`, `GOFLAGS` and your `.netrc` or `GOAUTH` are left alone, and a
module's version list still comes from its proxy.

Between the revisions of a sweep, and when you run `projections cache prune`, a
cache over its budget is trimmed: its least recently used entries are removed
until it holds three quarters of the budget, so it isn't trimmed again after
every revision. A build cache entry is a file (Go marks the entries it uses); a
module cache entry is a whole module version, its extracted directory with its
download's `.zip` and `.ziphash` (its small `.mod` and `.info` stay), or a
version control checkout Go fetched a module from directly, or a checksum
database record or tile Go cached (it fetches one again when it needs it). The
Go extractors mark the module versions they load. A Cargo target directory and a
projection's extractor cache are each one entry, removed whole, last used when
an extraction that had it last ended. A trim first moves a module version's
directory whole into `cache/evicting/`, out of Go's sight, so one stopped
halfway never leaves Go a version missing files (the next trim removes what is
left there), and makes it writable, as `go clean -modcache` does: Go makes
module versions read-only. Its use stays near its budget during a sweep, not
just after it. Because a tool may read what it cached a moment ago, trimming
waits for the extractions this process is running and holds new ones back until
it's done, and it leaves a cache alone while another Projections process is
extracting with it (`cache prune` reports it as busy).

Set a budget in bytes with the budget variable or in your
[user configuration](environments.md) (`config.json`); the variable wins:

```json
{"toolchainCaches": {"go": {"budgetBytes": 4294967296}, "goModules": {"budgetBytes": 8589934592}, "cargoTarget": {"budgetBytes": 17179869184}}}
```

`projections doctor` shows each cache's size, budget and directory, and warns
when one is over its budget (the Go caches whenever a definition runs a
toolchain, the others once an extractor has used them). Deleting a toolchain
cache is always safe: the toolchain rebuilds or downloads again what it needs (a
module cache's directories are read-only: `chmod -R u+w` it first).

## Extractor caches

A custom extractor may build or download things itself: a harness it compiles
against the examined revision's own crates, a tool it fetches, a parsed index of
a dependency. Its temporary directory is removed when it ends, and every
revision other than the checkout runs in a copy of its own, so it would build
them all again for every revision. So each custom extractor gets a directory of
its own, for its projection, that lasts across runs and the revisions of a
sweep: `extractor-caches/<key>` in the per-user cache, keyed by the repository,
the definition's project and the projection's ID. The runner names it in
`PROJECTIONS_EXTRACTOR_CACHE` and in the request's `cache.directory` (see
[process](../contracts/extractors.md#process)), and the SDKs read it as
`cacheDirectory` (`cache_directory` in Python and Rust, `CacheDirectory` in Go).
It replaces any `PROJECTIONS_EXTRACTOR_CACHE` the definition grants. When the
per-user cache can't hold it, the extractor gets a private one in its temporary
directory, removed when it ends; built-in extractors and containerized runs get
none.

It holds what makes an extraction faster, never what it says: build output and
downloads, not extractions or anything an extraction is read from. An extraction
must come out the same with the cache empty, full, or trimmed between two runs,
so nothing in it is part of an extraction's identity: the
[extraction cache](#extraction-cache)'s key, the definition digest and
provenance never include it, and `projections check` reruns the extractor with
whatever it holds. A sweep may extract several revisions of a projection one
after another with the same directory, and two processes may extract with it at
once, so write to it as a cache does: name what you keep by what it was made
from (a lockfile's digest, a version), write to a temporary name and rename it
into place, and treat anything missing as a miss. Its whole directory is trimmed
with the others, to 4 GiB across every projection by default
(`PROJECTIONS_EXTRACTOR_CACHE_BYTES`, or `toolchainCaches.extractor.budgetBytes`
in `config.json`), and deleting it is always safe.

To build a harness with Cargo there, write its manifest in the extraction's
temporary directory, depending on the examined revision's crates by their
absolute paths under `request.repository.root`. Send Cargo's intermediate files
to the cache with `build.build-dir`, and the harness's binary to a target
directory in the temporary directory (Cargo 1.91 or later):

```sh
cargo build --manifest-path "$TMPDIR/harness/Cargo.toml" \
  --config "build.build-dir=\"$PROJECTIONS_EXTRACTOR_CACHE/cargo-build\"" \
  --target-dir "$TMPDIR/target"
"$TMPDIR/target/debug/harness"
```

The registry crates and the harness's other dependencies are then built once and
reused by every later revision: for a harness that depends on `serde` and
`regex` through the revision's crate, the second revision of a comparison builds
in about a second, where a private build directory builds everything again for
each. Cargo names a crate outside the harness's workspace by its path from the
harness, which is different in every copy, so each revision's own crates still
build apart, and two extractions building at once wait for Cargo's lock on the
build directory. Keep the binary out of the shared directory: Cargo releases its
lock before a command runs it, so a concurrent build could replace it first.
Never build the examined revision's own workspace in the cache: Cargo names its
crates by their path within the workspace, which every revision shares, so it
could take one revision's build as another's. Build it with the
`CARGO_TARGET_DIR` the runner already sets.

## Generation store

[Generated values](../contracts/extractions.md#generated-values)—such as
summaries written by a language model—are judged by their basis. To keep the
same basis producing the same text, the runner maintains a generation store next
to the extraction cache at
`generations/<repository>/<SHA-256 of the projection ID>.jsonl`, with one entry
per declared path and
[basis digest](../contracts/extractions.md#generated-values).

The runner populates this store from extractions that pass validation, whether
they come from fresh runs, the extraction cache, or verified
[CI artifacts](#ci-artifacts-as-a-source). Once a key is stored, it keeps its
original value so the text converges on the first generation. Before invoking an
extractor, the runner writes the projection's stored entries to a private
temporary file and passes its path in the request (`generations.file`), or
mounts it read-only at `/generations.jsonl` under container isolation.
Extractors only read from it, and any extraction with generated values records
how many came from the store in `provenance.generated`.

When running a comparison, the runner extracts the before side first so the
after side can reuse the base's text for every unchanged basis—even on a cold
cache, such as in CI. Each projection keeps at most 16 MiB (evicting least
recently used entries first), with an overall cap of 128 MiB across repositories
(override with `PROJECTIONS_GENERATION_CACHE_BYTES`). Pass `--regenerate` to
withhold the snapshot from extractors so every generated value is produced
fresh; new results are recorded, though existing stored keys keep their earlier
values. Deleting the store is always safe.

## CI artifacts as a source

If CI has already extracted a commit, you don't need to extract it again
locally: just like test results, CI's run serves as the commit's official
extraction. Pass `--artifact DIR` to point at a downloaded `projections`
artifact (a directory containing `projections.artifact.json`), or pass
`--remote` to let the CLI download the artifact from this repository's newest
completed GitHub Actions run for that commit that published one, using `gh`
(targeting the `origin` remote; set `PROJECTIONS_GH` to use a different `gh`
binary).

The CLI reads a custom comparator from Git at the definition revision when
available and reports a disagreement with a v2 artifact's copy. To compare
without local commits, use
`projections compare -p ID --artifact BASE_DIR --artifact HEAD_DIR BASE_SHA..HEAD_SHA`
with full commit IDs. Both extractions must be compatible. The base artifact
supplies the verified comparator unless you explicitly choose
`--definition head`. A v0 or v1 judge requires its Git revision locally. An
imported file does not authenticate its run.

Downloaded artifacts are cached under `artifacts/<repository>/<run>/` in the
per-user cache, alongside a `<run>.json` record of the run. Downloading
artifacts and verifying attestations are the only network requests this feature
adds, and they happen only when `--remote` is passed. A CI extraction is reused
only when its file's SHA-256 matches the manifest, its own digest verifies, it
describes that exact clean commit, and its definition digest matches the active
definition. Reused extractions record `source: ci` and the run in their
provenance.

The Action projects only the commit each run checked out, so a comparison joins
extractions from separate runs. On a pull request that commit is GitHub's merge
commit, which no run is listed under: runs are looked up by the commit they ran
for, the pull request's head. So when a commit asked for is a merge commit, the
CLI also looks at the `pull_request` runs for its second parent and uses the one
whose artifact's manifest names that merge commit. Compare a pull request as CI
built it with `projections compare --remote --all <sha>^1..<sha>`, after
`git fetch origin <sha>` (see
[Comparing a pull request](../setup/ci.md#comparing-a-pull-request)).

When `--remote` or `--artifact DIR` is given and CI hasn't projected a side, the
CLI says so instead of silently extracting it locally. Each affected comparison
gets a notice such as "CI hasn't projected `files` at `abc1234def567`: run 123
is in_progress, so it may not be produced yet. It was extracted here instead."
The reason is one of: a run for that commit is still queued or in progress; the
run finished without publishing the artifact; its artifact recorded the
projection as not produced or failed (with its diagnostic); it projected it with
another definition; no run of the Projections workflow ran for that commit,
because its triggers (a `paths` filter, say) skipped it; a run of a workflow
file that uses the Action at that commit ran, but isn't counted as the
Projections workflow (its file isn't on the default branch, doesn't use the
Action there, or `ciWorkflows` doesn't name it), named with how to count it; or
no run of the Projections workflow has published an artifact for that commit. If
the side can't be extracted locally either, for example because its build
outputs exist only in CI, the error leads with that reason. Older artifacts
whose pull request runs stored comparisons still work: both sides of each
comparison document are reused.

Only authenticated extractions are marked `official: true`. With `--remote`, the
CLI downloads only from runs that GitHub's API reports as completed in this
repository for a `push` or for a `pull_request` whose head repository is this
same repository—never a fork's run, since a fork controls its own workflow files
and could upload arbitrary content. The run must also come from the Projections
workflow: either one named by `--ci-workflow FILE` or `ciWorkflows` in your
[configuration](environments.md) (a path, file name, or list), or otherwise a
workflow whose file on the default branch uses `githubnext/projections`. Its
provenance records
`ci: {repository, run, workflow, authentication: "download"}`. A run's
conclusion doesn't matter: the Action uploads the artifact before it fails the
job for a structural rule or `fail-on-error`, so a run that failed still
published its commit's extraction, which is verified like any other.

An `--artifact` directory is authenticated only through its attestation: when
combined with `--remote`, the CLI runs `gh attestation verify` on its manifest
(the Action attests it when
[`attest: true`](../setup/ci.md#attesting-the-artifact) is enabled) and requires
the attestation to name a run that passes those same checks
(`authentication: "attestation"`). Any other imported extraction is still
reused, but marked `official: false` with no `authentication` field because only
its manifest names the run. If GitHub cannot be reached (for example, `gh` is
unauthenticated, you are offline, or there is no `origin`), a matching import is
still used and labelled imported; if there is nothing to fall back on, the error
is reported.

Each download record captures the host, repository, run, workflow, and why the
workflow was accepted (`configured` or `uses-action`). It is reused only while
it still matches the current `origin` and passes the active policy—either named
by the current configuration, or accepted because it used the Projections Action
when no workflow is configured (never merely because an older configuration
named it). Older downloads without a complete record are ignored so `--remote`
re-checks and records the run cleanly. CI extractions are never copied into the
local extraction cache, ensuring their official status is evaluated fresh on
every run.

To check whether your local environment matches CI, run
`projections check --parity REV --remote`. It extracts the commit locally
without reusing anything and compares the result against CI's artifact for the
same commit and definition. Differences are reported as measurements rather than
errors (for example, "varies between this environment and CI run 4242 on 12% of
items") to surface environment drift. Just like `check`'s rerun comparison,
differences confined to declared `volatile` fields within their tolerances count
as a match.
