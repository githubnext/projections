# Dependency advisories

Advisories block only the change that brings them in
([decision 0123](../../.decisions/0123-dependency-advisories-block-only-their-change.md)):
a pull request fails when it adds a dependency, or moves one to a version, with
a known advisory, and nothing else about advisories blocks a pull request or a
release.

## On a pull request

The `dependency-review` job in `.github/workflows/ci.yml`, which `ci-ok`
requires, checks what the pull request adds or changes, at any severity and in
any scope:

- GitHub's dependency review reads the change through the dependency graph: npm,
  Cargo and the other manifests it inspects.
- An OSV check (`node tools/scripts/osv-scan.mjs --base HEAD^1`) reads the
  lockfiles listed below at the pull request's merge commit and at its base, and
  checks only the packages whose locked version the change adds or moves,
  comparing each lockfile with itself and names as their ecosystem does (PyPI's
  normalized names, NuGet's case-insensitive ones).

For npm and Cargo, where one lockfile can hold several copies and versions of a
package, the OSV check compares what each dependant resolves, by the name it
asks for. A dependant version that was locked before and now resolves a version
it didn't is a move. A new version of a dependant (an upgrade) counts only when
no version of it resolved that version before, so an upgrade's unchanged
dependencies and npm's hoisting and duplication aren't changes. A Python pin is
compared under its environment marker (a uv.lock version under its resolution
markers), as a NuGet package is under its target framework.

### Known misses

Lockfiles don't say which copy of a package is which, so the OSV check compares
sets, not copies. These are accepted limits: dependency review still reads the
change, and the scheduled scan finds any advisory it brings in by the next day.

- A copy of a dependant moving to the version another copy of the same dependant
  version already resolves isn't reported.
- An upgraded dependant moving to the version another of its versions already
  resolves isn't reported.
- A dependant moving to a version another copy already had can report its
  unchanged dependencies too.
- Poetry's markers aren't read, so swapping them between two locked versions
  isn't reported.
- Python markers are compared as text, not by the environments they cover, so
  splitting a pin into marked pins reports the version it keeps too.
- In an ecosystem the OSV check doesn't read (Ruby, PHP, Maven, Swift and the
  others only dependency review reads), dependency review's severity threshold
  passes an advisory that has no severity.

An advisory in a dependency the pull request leaves alone never fails it, even
when it edits the same manifest or lockfile.

## The scheduled scan

`npm run check:advisories` checks every locked dependency against
[OSV](https://osv.dev), which covers GitHub advisories and RustSec advisories
for Rust crates:

- npm and Cargo: the root `package-lock.json` and `Cargo.lock`.
- NuGet: every `packages.lock.json`. A .NET project keeps one by setting
  `RestorePackagesWithLockFile`; without it, its packages aren't checked.
- Go: every `go.mod`'s required modules, after its `replace` directives. Since
  Go 1.17 these are every module the build uses; `go.sum` also lists modules the
  build only consulted, so it isn't read.
- Python: exact pins (`name==version`) in every `requirements*.txt`, and every
  `uv.lock` and `poetry.lock`. A range such as `Django>=4.2,<6` names no one
  version, so it isn't checked.

Files under `fixtures/` and `testdata/` are test data and aren't scanned. The
script sends only package names and versions to `api.osv.dev` and never touches
npm's audit endpoint.

The **Advisories** workflow (`.github/workflows/advisories.yml`) runs it every
night and by hand (`gh workflow run advisories.yml`). It's the report: a run
fails when it finds an advisory that isn't allowed, and its job summary lists
every finding, with allowances no locked package needs any more. It's outside
`ci-ok` and the release's green-`main` requirement, so it blocks no pull request
and no release. Fix each finding by the smallest version bump the package feeds
offer, or allow it (below).

## At a release

`npm run tools -- version <version>` lists the advisories OSV knows in
dependencies the release adds or changes since the previous release's tag, and
the allowances due to be revisited by it, for the maintainer to weigh before
tagging ([releasing](releasing.md#bumping-the-version)). They never fail the
release: the previous release already shipped any dependency it didn't change.
Fix one with a version bump, or allow it with a reason and a later `revisit`.
`--offline` skips the listing, and
`node tools/scripts/osv-scan.mjs --base <previous tag> --warn --revisit <version>`
makes it by hand.

## Allowed

[`.github/advisory-allowances.json`](../../.github/advisory-allowances.json)
lists the advisories the repository accepts, not issues. Each allowance names
its advisory IDs (as OSV reports them: `GHSA-…`, `RUSTSEC-…`), the reason it
doesn't apply or can't be fixed yet, what lets it go (`exit`), and the
Projections release by which it's revisited (`revisit`). The scheduled scan,
both pull request checks and the release listing read it. Remove an allowance
once its fix lands; the scheduled scan names those no locked package needs.

## Overrides

The root `package.json` `overrides` block pins transitive dependencies to
patched versions when their direct dependants haven't widened their ranges yet.
Keep each override scoped to the specific dependant that needs it.

- `@joshwooding/vite-plugin-react-docgen-typescript` is pinned to `glob` 15.0.5
  or later (covering GHSA-3g3m-2fjr-6pw4, GHSA-hp5p-9wvv-f553,
  GHSA-c2rc-mfgr-7g6v and GHSA-ph72-6qx5-m2gq, the last fixed only in 15, and
  transitively `minimatch` 11 for GHSA-g3hv-75wg-m249). `@storybook/react-vite`
  pulls in this plugin, whose latest release (0.7.0) still asks for `glob` 13.
  It calls only `globSync`, which `glob` 15 keeps. Storybook docgen is disabled
  (`typescript.reactDocgen` in `tools/storybook/.storybook/main.ts`), and the
  Storybook build passes with the override. Remove it once the plugin supports a
  patched `glob`.
- `eslint`, `@eslint/config-array`, and `@typescript-eslint/typescript-estree`
  are pinned to `minimatch` 11 for GHSA-g3hv-75wg-m249.

Note that npm 11 doesn't always re-resolve an existing lockfile entry after you
edit an override. If `npm ls glob` still reports the old version, run
`npm update <dependant>` (here, the docgen plugin) and verify again.
