# How the CI planner decides

The Projections workflow (`.github/workflows/ci.yml`) runs what
[`.github/ci-rules.json`](../../.github/ci-rules.json) decides for a change.
[What CI runs](../../CONTRIBUTING.md#what-ci-runs) says what runs for a draft, a
pull request, a push to `main` and the nightly run. A pull request's CI runs
only what its change reaches: on Linux, with the browser suites in Chromium, and
on macOS, Windows and WebKit only for platform-dependent code, the
`ci:platforms` label or a full run. A break only those platforms show is caught
by the nightly run rather than before merging, which
[0226](../../.decisions/0226-merge-on-own-checks.md) accepts. Every rule carries
a description, and the rules' schema is generated from
`tools/cli/src/lib/ci-rules.schema.ts` (`node tools/scripts/ci-schemas.mjs`).

The planner (`tools/cli/src/lib/ci-plan.ts`, `ci-modes.ts`) evaluates in this
order:

1. **Each changed file gets one class**, and nothing else happens to it. The
   first rule in `files` whose paths match it gives the class. A `docs` file
   that a crate reads by path, or a generator reads or writes, is `checks`
   instead (the Linux checks run every crate's tests and generator's check). A
   file no rule matches is `code` when a workspace or crate contains it or
   anything reads it, and `full` otherwise. The classes:
   - `full`: run everything.
   - `docs`: documentation; a change of only docs files runs the `docs` job
     alone.
   - `checks`: the Linux checks alone.
   - `code`: touches the workspace or crate containing the file and those that
     read it by path (`include_str!`, `CARGO_MANIFEST_DIR`, a renderer's
     `scenarios.json`); with neither, the Linux checks alone.
   - `lockfile` (`package-lock.json`, `Cargo.lock`): `code` for the workspaces
     and crates whose resolved dependencies changed compared with the merge
     base, and `full` when the root's own tooling changed.
2. **A full run runs every job** but those limited to other `events`, on every
   platform: nightly, manual runs, the `ci:full` label, any `full` file, and a
   push that holds the `smoke` section's `full` (the release version bump). A
   draft without `ci:full` runs only the `draft` section's jobs instead, and a
   push to `main` only the `smoke` section's set. A push's change is every file
   changed since the branch's commit before it (`github.event.before`), however
   many commits it holds; a push with none to compare (a new branch, a
   force-push, a commit that can't be fetched) runs everything.
3. **Touched and reached units.** The `code` files give the touched workspaces
   and crates. Those, and everything depending on one that contains or builds in
   a changed file, are reached. A crate whose tests alone read a file is touched
   (its own suites run), but its dependants aren't reached through it.
4. **Each job's `when`** is evaluated against the changed paths and the touched
   and reached units. `{"changes": globs}` looks at paths whatever their class:
   `action.yml` is `code` and also selects the jobs whose `changes` name it, and
   `Cargo.lock` is a lockfile and also a Rust change.
5. **Browser suites.** Each suite runs when the change reaches it or a workspace
   its `test:browser` script builds, or when its own `when` holds. Suites with
   `shards` run in their own jobs; the rest share `browser (rest)`. The renderer
   harness's `narrow` leaves the other renderers' tests out when only some
   renderers changed.
6. **Platforms.** The `platforms` section's jobs and matrix entries (macOS and
   Windows), `browser-macos` and the WebKit projects run only in a full run,
   with the `ci:platforms` label, or when the `platform-dependent` condition
   holds: the CLI's OS layer (processes, supervision, standard streams, signals,
   executables, links, toolchain caches), the extractor SDK's processes, tools
   and paths, the CLI's packaging scripts, the GitHub Action, the VS Code
   extension, the files guarded whole for one OS (`windows.rs`, `#![cfg(…)]`
   test files, Go files named for an OS; a test keeps the list complete), an
   edit inside code guarded for one OS (`osGuarded`: the planner reads the whole
   file, before and after, to find each `#![cfg(…)]`, `//go:build` and OS
   `#[cfg(…)]` and the item it covers, so an edit deep inside a
   `#[cfg(windows)] mod` counts though its hunk shows no guard), and changed
   lines that test the OS (`cfg!(windows)`, `process.platform`, `runtime.GOOS`
   and the like, which `{"contains": [regex]}` finds in the changed lines and
   three around them). Otherwise the browser suites run in Chromium alone, each
   in its `chromiumShards`.

A `when` is `"always"`, `"never"` (full runs only), `"docsOnly"`, `"osGuarded"`,
`{"if": condition}`, `{"changes": globs}` (or
`{"changes": {"facts": "mutants" | "coverage"}}`, files a mutants or coverage
config in `.cargo` names), `{"contains": regexes}` (a changed code file's
contents), `{"touches": group}`, `{"reaches": group}`, `{"any": [...]}` or
`{"not": ...}`. `groups` name sets of workspaces and crates by glob, `@group`,
`{"kind": "crate"}` or a fact the repository states elsewhere
(`{"facts": "coverage"}`, the crates `.cargo/coverage.json` measures).
`conditions` name the predicates jobs share, such as `rust` and `platform`.

The graph comes from code: `ci-facts.ts` reads the graph `tools affected` does,
plus edges no manifest declares: files read by path, what a workspace's `build`
script compiles, and renderers under the harness's `testDir`.

`npm run tools -- ci explain [files]` explains a plan: each file's class and
rule, how each unit was reached, and each job and suite with its `when` traced.
The `changes` job uploads the plan as the `ci-plan` artifact, and
[what CI runs for what](ci-plan.md) lists each case's plan. On `main`, `ci-miss`
reports each failed job the merged pull request's plan skipped that passed on
the parent commit: a likely gap in the rules. It only reports.
