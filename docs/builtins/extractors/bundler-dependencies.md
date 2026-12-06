# Bundler dependencies

This extractor maps a Ruby project's gems as its `Gemfile.lock` records them:
the gems the Gemfile declares, the versions Bundler locked, and every gem those
pull in. Compared across a pull request, it shows which gems were added,
removed, upgraded or downgraded, and what pulls them in.

<!-- generated: facts -->

- ID: `bundler-dependencies`
- Extraction schema: [`graph/v0`](../../reference/schemas/graph.md)
- Drawn by default with: [`dependencies`](../renderers/graph.md)
- Needs `--trust`: No (`none`)
- Default timeout: 30 seconds (`execution.timeoutMs` 30000)
- Suggested when the repository has: `Gemfile.lock`, `gems.locked`,
  `**/Gemfile.lock`, `**/gems.locked`

<!-- end generated: facts -->

## When to use it

Use it in a Rails application, a Ruby service or a gem that commits its
`Gemfile.lock` (or `gems.locked`), to review dependency changes as a graph
rather than a lockfile diff. A `bundle update rails` that moves two dozen gems,
a new gem and everything it brings, or a Git dependency moving to another commit
all stand out.

It only reads the lockfile, so it runs on any pull request without `--trust`,
needs no Ruby, and reads any revision in history.

It covers Bundler only. For Node use
[`workspace-dependencies`](workspace-dependencies.md), for Rust
[`cargo-dependencies`](cargo-dependencies.md), for Python
[`python-dependencies`](python-dependencies.md), for Elixir
[`mix-dependencies`](mix-dependencies.md), for Go
[`go-dependencies`](go-dependencies.md), and for .NET
[`nuget-dependencies`](nuget-dependencies.md).

## What it reads

The lockfile's sources (`GEM`, `GIT`, `PATH`, `PLUGIN SOURCE`) with each gem
they lock and what it depends on, `DEPENDENCIES` (what the Gemfile declares),
`PLATFORMS`, `RUBY VERSION` and `BUNDLED WITH`. The Gemfile itself is Ruby code
and isn't read.

The project is a `project` card named after its Gemfile, carrying its platforms,
Ruby and Bundler versions. Each locked gem is a `package` with its `version` and
source: the gem server, `git+<url>` with the locked `revision` and branch or
tag, or a `PATH` directory. A `PATH` gem inside the repository (the gem's own
gemspec, or an engine) is drawn as a workspace member. A gem locked for several
platforms is one package. Bundler locks one version of each gem, so a gem's name
is its identity and an upgrade, even a major one, is one modified package.

## Options

<!-- generated: inputs -->

| Input      | Meaning                                                                                                    |
| ---------- | ---------------------------------------------------------------------------------------------------------- |
| `lockfile` | Repository-relative Gemfile.lock or gems.locked; default Gemfile.lock, or gems.locked when only it exists. |

<!-- end generated: inputs -->

## What a comparison shows

- **Added or removed gems**: a new gem with everything it pulls in, or a gem no
  longer locked.
- **Upgrades and downgrades** as modified packages, which the
  [`dependencies`](../renderers/graph.md) renderer labels by the part of the
  version that moved (`Minor upgrade`) and tallies in its summary bar, with how
  many direct dependencies changed.
- **A Git gem's new commit**, even when its version stays the same.
- **Requirement changes**, such as `rails (~> 7.1.3)` becoming `(~> 7.1.4)` in
  `DEPENDENCIES` or a gem's own requirement on another.
- **The project's platforms, Ruby and Bundler versions**, as a modified project.

Unchanged transitive gems collapse into summary cards ("12 more packages");
toggle **All packages** to expand them.

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "bundler-dependencies",
  "id": "bundler-dependencies",
  "presentation": {
    "versionAttributes": [
      "version",
      "revision",
      "tag",
      "ref",
      "ruby",
      "bundler"
    ]
  },
  "renderer": "dependencies",
  "title": "Bundler dependencies"
}
```

<!-- end generated: definition -->

For a lockfile outside the repository root, set `lockfile`;
`projections explore` proposes one definition per top-most lockfile when the
root has none.

## Limitations

- `Gemfile.lock` records neither Gemfile groups (`development`, `test`) nor
  platform conditions, so every declared gem is a dependency of the project. A
  gem declared for platforms the lockfile doesn't lock (`tzinfo-data` on
  Windows) shows with its requirement and no version.
- Platform-specific variants of a gem are one package, with the dependencies of
  every platform.
- Because it reads the lockfile rather than querying a gem server, it doesn't
  include vulnerability data, licenses or gem contents.

## Related

- [`graph`](../renderers/graph.md): draws this graph with its `dependencies`
  presentation.
- [`workspace-dependencies`](workspace-dependencies.md),
  [`cargo-dependencies`](cargo-dependencies.md),
  [`nuget-dependencies`](nuget-dependencies.md),
  [`python-dependencies`](python-dependencies.md),
  [`go-dependencies`](go-dependencies.md) and
  [`mix-dependencies`](mix-dependencies.md): the same dependency graph for other
  ecosystems.
- [`rails-schema`](rails-schema.md) and [`rails-routes`](rails-routes.md): a
  Rails application's database schema and routes.

## How it works

See the
[package README](../../../packages/extractors/bundler-dependencies/README.md)
for the reading rules and the extraction model.

## Build your own

Consider a custom extractor when you need what the lockfile doesn't say: Gemfile
groups, evaluating the Gemfile for one platform, or the gems a Rails engine
loads at boot. To draw the same graph differently, keep this extractor and write
a custom renderer.

[Write your first extractor](../../guides/first-extractor.md) walks through a
complete example, and
[Extraction schema](../../guides/schemas.md#extraction-schema) documents the
output format.
