---
description: "The gems a Gemfile.lock locks, read without Ruby (graph/v0)"
---

# Bundler dependencies — `graph/v0`

Reads a Bundler project's `Gemfile.lock` (or `gems.locked`) from the revision's
files: the gems it locks from each source, what each gem depends on, and the
gems the Gemfile declares. Nothing runs: no Ruby, no Bundler, no network, so it
needs no `--trust` and reads any history revision. The user guide is
[its page](../../../docs/builtins/extractors/bundler-dependencies.md).

## Inputs

<!-- prettier-ignore -->
| Key | Meaning |
|---|---|
| `lockfile` | Repository-relative lockfile. Default `Gemfile.lock`, or `gems.locked` when only it exists. Any `*.gemfile.lock` (an Appraisal gemfile's, say) works too. |

The lockfile is the subject: a revision without it is
[absent](../../../docs/contracts/extractions.md#presence).

## Reading the lockfile

`src/lockfile.rs` reads the sections Bundler writes, as
`Bundler::LockfileParser` does:

- `GEM`, `GIT`, `PATH` and `PLUGIN SOURCE`: each source's `remote:` lines and
  options (`revision`, `branch`, `tag`, `ref`, `glob`), and under `specs:` each
  locked gem, `name (version)` or `name (version-platform)`, with the gems it
  depends on and their requirements (`actionpack (= 7.1.4)`). The version runs
  to the first `-`, as in Bundler.
- `DEPENDENCIES`: what the Gemfile declares, with its requirements; the `!` a
  gem from a source of its own carries is dropped.
- `PLATFORMS`, `RUBY VERSION` and `BUNDLED WITH`. `CHECKSUMS` and any section a
  newer Bundler adds are skipped; merge conflict markers are an error.

## Model

<!-- prettier-ignore -->
| Entity | `id` | `kind` | `data` |
|---|---|---|---|
| The project | `project-root` | `project` | `path` (the lockfile's directory), `platforms`, `ruby`, `bundler` |
| A locked gem | `package:<name>` | `package` | `version`; `source` (the gem server's URL, `git+<url>`, or the `PATH` directory); `revision`, `branch`, `tag`, `ref` and `glob` for Git; `workspaceMember` for a `PATH` gem inside the repository; `plugin` for a plugin source |
| A declared gem no platform locks | `package:<name>` | `package` | none |

The project's label is the Gemfile the lockfile locks (`Gemfile`, `gems.rb`).
Bundler locks one version of each gem, so a gem's name is its identity: an
upgrade, even across a major version, is one modified package, and its version
is data. The specs that lock one gem for several platforms
(`nokogiri (1.16.7-x86_64-linux)`, `nokogiri (1.16.7-arm64-darwin)`) are one
package with the dependencies of all of them; the platforms are only the
project's `platforms`. Two versions of one name, which Bundler never writes, are
told apart as `package:<name>@<version>`.

Relationships are `depends-on` (ID `depends-on:<from>:<to>`): from the project
to each gem `DEPENDENCIES` declares, and from each gem to each it depends on,
with the requirement as `data.version` and the label. A gem nothing declared
reaches (a hand-edited or stale lockfile) is kept, with a relationship from the
project marked `data.indirect`, which the `dependencies` renderer folds into the
project's summary rather than counting as direct. `metadata` names the
`lockfile`, the dependencies no spec locks (`unresolved`, `[from ID, name]`;
Bundler itself, which no lockfile locks, is left out) and `limitations`.
Entities and relationships are sorted by ID; evidence names the lockfile line.

## Tests

`tests/fixtures/rails-app/v1` and `v2` are one Rails application's lockfile a
release apart, each read by Bundler's own `Bundler::LockfileParser`. They are
committed as `Gemfile.lock.fixture` so GitHub's dependency graph doesn't read
their old pins as this repository's dependencies; the tests copy them in as
`Gemfile.lock`. `tests/lockfile.rs` compares `v2` with `rails-app.expected.json`
(`PROJECTIONS_UPDATE_GOLDEN=1` rewrites it), checks direct and transitive
dependencies, Git and path sources, an upgrade across the two revisions, a gem
library's `gems.locked`, and a revision without the lockfile.
