---
description: "The packages a mix.lock locks and each mix.exs declares, read without Elixir (graph/v0)"
---

# Mix dependencies — `graph/v0`

Reads an Elixir project's `mix.lock` and `mix.exs` (an umbrella's applications'
too) from the revision's files: the Hex and Git packages it locks, what Hex
records each depending on, and the dependencies each project declares. Nothing
runs: no Elixir, no Mix, no network, so it needs no `--trust` and reads any
history revision. The user guide is
[its page](../../../docs/builtins/extractors/mix-dependencies.md).

## Inputs

<!-- prettier-ignore -->
| Key | Meaning |
|---|---|
| `root` | Repository-relative directory holding `mix.exs` and `mix.lock`. Default `"."`. |

The project is the subject: its `mix.exs`, else its `mix.lock`. A revision with
neither is [absent](../../../docs/contracts/extractions.md#presence); one with a
`mix.exs` and no lockfile shows the declared requirements without versions.

## Reading the files

`src/term.rs` reads Elixir literals: maps (`"name": …` and `key => …`), tuples,
lists, keyword lists (a tuple's trailing `key: value` pairs are one, as in
Elixir), atoms, strings and numbers. Anything else, a function call or an
operator (`runtime: Mix.env() == :dev`), is read past as an expression, so one
dynamic option doesn't hide the rest.

- `mix.lock` (`src/mix.rs`): each entry's SCM. A Hex entry
  (`{:hex, package, version, checksum, managers, dependencies, repository, checksum}`,
  or the shorter tuples older Mix wrote) gives its version, Hex package,
  repository, build managers and dependencies with their requirements and
  `optional`. A Git entry (`{:git, url, commit, options}`) gives its URL, commit
  and `branch`, `tag` or `ref`.
- `mix.exs`: the list `def project` returns, for `app`, `version`, `apps_path`
  and `deps`, either a literal list or a call (`deps: deps()`) of a function
  that returns one directly (comments may come between). Each
  `{:name, requirement, options}` gives the requirement, `only`, `optional`,
  `in_umbrella` and `path`; a requirement or options written as code
  (`{:phoenix, @phoenix_version}`) are left out, the dependency kept, and a
  limitation says so. `mix.exs` is never run: a list built by code
  (`base() ++ extra()`, or an item that isn't a dependency tuple) can't be read,
  and the project then depends on the locked packages no other package depends
  on, with a limitation saying so.
- An umbrella (`apps_path`) is read with each application's
  `<apps_path>/<name>/mix.exs`.

## Model

<!-- prettier-ignore -->
| Entity | `id` | `kind` | `data` |
|---|---|---|---|
| The project | `project-root` | `project` | `path` (`.`), `version` |
| An umbrella application | `project:<app>` | `project` | `path` (relative to the root), `version` |
| A locked package | `package:<name>` | `package` | `version` (Hex); `source` (the Hex repository, `hexpm`, or `git+<url>`); `revision` and `branch`, `tag` or `ref` (Git); `package` when the Hex package is named otherwise; `managers`; `scm` for an SCM other than Hex and Git |
| A path dependency, or one not locked | `package:<name>` | `package` | `source` (a path dependency's directory) |

A project's label is its `app`, else its directory's name. An umbrella's root
that declares no dependencies of its own isn't drawn. Mix locks one version of
each package, so its name is its identity: an upgrade, even across a major
version, is one modified package, and its version is data.

Relationships are `depends-on` (ID `depends-on:<from>:<to>`): from each project
to each dependency it declares (to the application for `in_umbrella` or a path
inside the project; a path or `in_umbrella` dependency is never matched to a
stale lock entry of its name), with `data.version` (the requirement, also the
label), `only` and `optional`; and from each locked package to each locked
package it depends on, with the requirement and `optional`. An optional
dependency nothing locks is left out. A locked package nothing declared reaches
is never a dependency of the project. When reading saw every declaration (each
project's manifest and `deps`, every path dependency's project) and no Git
dependency is locked, it is a stale entry Mix doesn't install
(`mix deps.unlock --unused` removes it), left out and named in `metadata.stale`.
Otherwise it may be what a Git dependency (whose dependencies `mix.lock` doesn't
record), a path dependency outside the projects, or a `deps` list reading can't
follow needs, so it is kept, unconnected, with `data.unreferenced`. `metadata`
names the `lockfile`, the dependencies that resolve to nothing (`unresolved`,
`[from ID, name]`) and `limitations`. Entities and relationships are sorted by
ID.

## Tests

`tests/fixtures/phoenix-app/v1` and `v2` are a Phoenix 1.7 application's
`mix.exs` and `mix.lock` a few releases apart, in the form `mix phx.new` and
`mix deps.get` write them (the checksums are placeholders); `umbrella` is an
umbrella whose web application depends on its core one. `tests/lockfile.rs`
compares `phoenix-app/v2` with `phoenix-app.expected.json`
(`PROJECTIONS_UPDATE_GOLDEN=1` rewrites it) and checks direct and transitive
dependencies, optional ones, a Git dependency's commit and tag, upgrades across
the two revisions, the umbrella's applications and a revision without the
project.
