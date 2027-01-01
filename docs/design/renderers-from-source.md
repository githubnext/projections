# Renderers from source, in artifacts and hosted views

Status: **design; the main questions are decided** (see [Decided](#decided)).
Nothing here is built yet beyond the parts noted. Revised on 2026-12-18: the CLI
doesn't embed a bundler. A renderer's output comes from the team's own build,
and Projections supplies the runtime and the trust and artifact rules around it
(see
[Considered and rejected: an embedded bundler](#considered-and-rejected-an-embedded-bundler)).

It covers three problems together because they share one answer:

1. A repository's own custom renderer has to be built and its output committed
   before the repository can see itself
   ([#996](https://github.com/githubnext/projections/issues/996)).
2. CI artifacts carry no renderer, so the pull request comment's images, the
   interactive viewers and the pull request's Artifacts tab draw every
   projection with the built-in renderer for its schema
   ([pull request comments](../setup/pull-request-comments.md)).
3. A hosted view of CI artifacts never loads a repository's renderer
   ([security architecture, Layer 6](../guides/security.md#layer-6-nothing-from-a-pull-request-runs-in-a-hosted-view)).

File references are to this repository at `60dce36a` unless noted.

## The design in brief

- **Two ways to get a renderer's output.** A definition names the renderer's
  package (`"renderer": {"source": "renderer"}`), and the package's
  `renderer.json` says where its output is: `output`, a built directory or a
  plain HTML file, or `build: {command, output}`, a command the team's own
  toolchain runs (`npm run build:renderer`, say) and the directory it writes.
  Nobody has to commit `dist/`.
- **Building is the team's code, so it needs trust.** Running `build.command`
  runs repository code, under the same rule as a custom extractor or an
  extension running team code: only with `--trust`. Drawing a custom renderer
  needs trust too, as today. Projections never installs anything; the command
  uses what the team installed.
- **Any framework, or none.** Projections doesn't bundle, so it doesn't care how
  the output was made: the kit's React half, the framework-free kit, Lit,
  Preact, Svelte, Vue, or a raw HTML file with nothing to build.
- **The runtime and the dev server come through a Vite plugin.** The SDK ships a
  Vite plugin, growing out of today's `rendererConfig`, that treats the shared
  runtime (`sdk`, or `react` on top of it) as external and writes the output
  layout hosts read, and that works with the team's own dev server. Other
  bundlers treat the runtime as external by a documented contract. Locally, the
  viewer runs `build.command`, or loads from the team's running dev server. A
  renderer may also bundle everything (`none`).
- **Exact runtimes travel with the output.** A build names each runtime it was
  built against by digest and carries a copy, so a host composes it with exactly
  that runtime, whatever version the CLI is.
- **In CI the renderer is just another built output.** Projections runs last,
  after the job's own build, so the renderer's output is there like any other
  build output, and the producer puts it in its artifact (version 3),
  content-addressed. For a pull request, the **base branch's push run** supplies
  the renderer, as it supplies the comparator: only code already merged ever
  draws, and a pull request can't change how its own changes are drawn.
- **The grant is the repository's, recorded.** A consumer draws the base run's
  renderer only when that run had `trust: true`, which its manifest already
  records. Every surface labels which renderer drew and offers a switch to the
  built-in one.
- **Custom renderers draw by default.** Wherever the grant exists, every surface
  draws the repository's renderer without being asked.
- **Hosted views follow the same rule.** A hosted view may draw a repository's
  renderer from a verified base push artifact under the conditions in
  [Hosted views](#hosted-views). Nothing from a pull request ever runs in one.

The smallest useful slice is `output` and `build` locally (#996); the runtime
plugin, CI artifacts and hosted views follow. See [Phasing](#phasing),
[Decided](#decided) and [Still open](#still-open).

## Today

**A custom renderer is a committed bundle.** The definition's `renderer` is a
built-in ID or `{bundle, sources?}`, where `bundle` is a directory holding
`index.html` and `renderer.json` ([definitions](../contracts/definitions.md)).
The scaffold builds it with Vite and `rendererConfig` from
`@githubnext/projections-sdk/vite`, which writes one self-contained `index.html`
with every script and style inline (`packages/renderers/sdk/src/vite.ts`,
`rendererBundlePlugin`). The guide says to commit `dist/` beside the sources
([first projection](../setup/first-projection.md#3-write-its-renderer)), and
`projections check` warns when the bundle is older than its sources
([commands](../runner/commands.md)). Each bundle inlines everything it imports:
a small renderer of a couple of kit `DataTable`s commits about 600 KB of
minified output, most of it React, the kit and the SDK (#996). React is already
optional: a renderer can depend only on the SDK, use the framework-free kit
(`@githubnext/projections-sdk/kit`) and connect with `connectRenderer` from
`/renderer`
([develop a renderer, with or without React](../guides/develop-a-renderer.md#with-or-without-react);
[`examples/renderers/minimal`](../../examples/renderers/minimal)).

**Renderers are already built by the CLI, with trust.** The CLI service runs a
renderer package's `watch` or `build` script when its sources are saved, so
edits reach VS Code and the viewer without a separate terminal
(`packages/cli/src/renderer_builds/mod.rs`;
[VS Code, renderer builds](../guides/vscode-side-bar.md#renderer-builds)). That
runs npm scripts, which are repository code, so it runs only with `--trust`.

**A custom renderer needs trust to run, everywhere.** It's repository code
whichever revision supplies it, the default branch's included
([trust contract](../contracts.md#trust); [renderer trust](renderer-trust.md)).
The decision reads only the definition (`Runner::renderer_requires_trust`,
`packages/cli/src/runtime/components.rs:111`). Without trust every host draws
with the built-in renderer for the extraction's schema and says why.

**The sandbox is uniform.** Every host loads a renderer in
`<iframe sandbox="allow-scripts">` under `RENDERER_CSP`
(`packages/cli/src/service/assets/mod.rs:25`): `default-src 'none'`,
`connect-src 'none'`, `frame-src 'none'`, `form-action 'none'`,
`sandbox allow-scripts`. The frame gets an opaque origin and can't read files,
call APIs or fetch anything. It can still navigate itself
([Layer 4](../guides/security.md#layer-4-renderers-run-in-sandboxed-frames)),
which is why choosing a renderer is a trust decision.

**CI artifacts carry data, not code.** The producer (the root Action) projects
the commit it checked out and uploads a `projections` artifact; since
[#1234](https://github.com/githubnext/projections/pull/1234) its manifest is
version 2 and carries each custom comparator file once, by SHA-256
([CI artifacts](../contracts/saved-documents.md#ci-artifacts)). Consumers (the
`workflow_run` pull request workflow) only combine artifacts, and for a pull
request the base branch's push run supplies the comparator. No renderer code
travels, so compare draws the comment's images, the `--html` viewers and the
`--pr-artifact` pages with built-in renderers
([pull request comments](../setup/pull-request-comments.md)).

**The Artifacts tab page is a constrained document.** GitHub's preview runs an
`embedded_html` artifact in a frame that allows inline scripts but no
WebAssembly, Workers, network or `blob:` frames, and takes at most 16 MiB. So
the page holds the CLI's Engine's answers about its comparison instead of an
Engine, and loads renderer frames as `srcdoc`
(`packages/cli/src/html_export/pr_artifact.rs`; CHANGELOG 0.8.0). Custom
renderers are left out.

## Goals and non-goals

Goals:

- A repository draws its projections with its own renderer without committing
  build output: the CLI runs the team's build, or reads output the team's CI job
  built.
- The renderer builds with the team's own toolchain, so `npm run dev`, the
  team's dev server and the build that draws behave the same.
- Any web framework, or none. The kit's React half is the default way to write a
  renderer, never a requirement.
- Pull request comments, interactive viewers, the Artifacts tab and hosted views
  draw with the repository's merged renderer, forks included, without running
  anything from the pull request.
- One trust story across surfaces, consistent with "repository code needs
  explicit trust".

Non-goals:

- Owning a bundler. Teams already have one, and one bundler wouldn't fit them
  all.
- Drawing a pull request's own (unmerged) renderer on any shared surface.
- Making renderers safe to run without anyone's grant. The sandbox contains a
  renderer; it isn't a reason to run code nobody vouched for.

## Getting a renderer's output

### The renderer's `renderer.json`

A definition names the renderer's package directory:

```json
"renderer": {"source": ".github/projections/service-map/renderer"}
```

The package's own `renderer.json` holds the manifest's fields (`name`, `title`,
`handles` and optionally `comparisonModes`, `accepts`, `nouns` and `nests`,
[#1316](https://github.com/githubnext/projections/pull/1316)) and one of two
ways to get the output:

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "service-map",
  "title": "Service map",
  "handles": [],
  "build": {"command": ["npm", "run", "build:renderer"], "output": "dist"}
}
```

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "release-notes",
  "title": "Release notes",
  "handles": [],
  "output": "index.html"
}
```

- **`output`**: output that's already there. A directory the team built some
  other way (a committed `dist/`, or one the CI job's build wrote), or a single
  HTML file: a raw HTML renderer with nothing to build. Reading it runs nothing.
- **`build: {command, output}`**: an argv array the CLI runs in the package's
  directory, and the directory it writes. It's the team's toolchain, whatever it
  is: `npm run build:renderer`, `pnpm --filter renderer build`, `make renderer`.

Paths are relative to the package and stay inside it. The file's schema is
`renderer-source/v0.json`; its build fields from
[#1302](https://github.com/githubnext/projections/pull/1302) are replaced (see
[Migration](#migration-and-check)).

`{bundle: dir}` keeps working, read as a source whose `output` is `dir`.

### Building runs the team's code

Running `build.command` is running repository code, so it needs `--trust` (a
trusted workspace in VS Code, `trust: true` in the Action): the same rule as a
custom extractor, or an extension running the team's code. The CLI runs it as it
runs a custom extractor: from an argv array, never through a shell, with `PATH`,
a fixed locale and the environment variables the definition grants, under a
timeout and an output cap
([Layer 1](../guides/security.md#layer-1-extractors-run-in-your-ci-with-your-toolchain)).

Without trust, nothing runs. Output that's already there can still be read, for
`check` to validate its manifest, but a custom renderer draws only with trust,
as today ([trust contract](../contracts.md#trust)).

Projections doesn't download or install anything for a build (decided; see
[Decided](#decided), the downloads rule). The command uses whatever the team
installed, as its own build does; if a dependency is missing, the command fails
and says so in its own words.

### Running the build locally

The CLI service already runs a renderer package's `watch` or `build` script when
its sources are saved (`packages/cli/src/renderer_builds/mod.rs`). That
machinery runs `build.command` instead: when a view opens the projection and its
`sources` (by default the package, less the output `build` writes) changed since
the last successful build, and on save while a view shows it. Its state
(building, built, failed, with the command's output) reaches the viewer, VS
Code's task terminal and Problems, and the agent, as today.

The build runs in place, in the checkout, because that's where the team's
install is. So it builds the working tree. Drawing another revision's renderer
locally needs that revision built with its own dependencies installed; see
[Still open](#still-open).

A failed build draws nothing new: the host falls back to the built-in renderer
for the schema and says the renderer couldn't be built, with the first lines of
the command's output. It never draws the output an earlier build left behind: a
stale renderer drawing new data is how a reader gets misled.

### What an output holds

An output is one of:

- **A self-contained document**: an `index.html` with everything inline, as
  bundles are today (`runtime` `none`, or a raw HTML renderer), beside an
  optional `THIRD_PARTY_NOTICES.txt`.
- **A build against a shared runtime**: `renderer.js` and `renderer.css` (the
  renderer's own code), the built `renderer.json` naming the runtimes it was
  built against by digest, a copy of each of those runtimes under `runtimes/`,
  and `THIRD_PARTY_NOTICES.txt`. The host composes the frame's document from
  them ([The shared runtime](#the-shared-runtime)).

The manifest the host reads is the built `renderer.json` when the output has
one, else the package's own.

### Committed output

Committed output keeps working (decided): `output: "dist"` with `dist/`
committed, or `{bundle}`. It's how a renderer someone else built travels, and a
team that prefers to commit can.

Supporting it is worth it unless it gets messy. Messy would look like any of
these, and any one is the signal to revisit:

- A surface needs a second way to draw: a host that can't serve committed output
  the way it serves a build, so every host carries two frame paths.
- Artifacts or hosted views need rules for committed output that builds don't
  need: separate limits that keep growing, or checks that can't be made on it.
- Checks or migration need special cases for committed output that the
  conformance suite can't cover with one renderer.

## The shared runtime

### What it is

The runtime is optional, and comes in layers. Each is built once per release of
the SDK, by Projections' own build, into one script that exposes its public
entry points to renderer code:

| Runtime | Supplies                                                                                                                               | For                                                                      |
| ------- | -------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| `sdk`   | The framework-free renderer SDK and kit: `@githubnext/projections-sdk/renderer`, `/kit` and `/kit/base.css` (`/schemas` is types only) | Plain DOM renderers, and renderers on a framework they bundle themselves |
| `react` | `sdk`, plus `react`, `react-dom`, `/kit/react`, `/renderer/react` and `/kit/react.css`                                                 | Renderers on the kit's React half, the scaffold's default                |
| `none`  | Nothing                                                                                                                                | A renderer that bundles everything it imports, as a bundle does today    |

`react` is a layer on `sdk`: a frame that uses it gets both scripts, and a page
that draws both kinds holds `sdk` once.

A renderer frame's policy grants no source, so a frame can't fetch a runtime
from anywhere. The host composes each frame's document from the runtimes and the
renderer's build: a `<style>` and a `<script>` for each. A React kit renderer's
document is about the size of today's bundle; an `sdk` renderer's is smaller.
What shrinks is everything stored and shipped: a KB-sized build, an artifact
that carries each runtime once whatever the number of renderers, and pages like
`--html` that hold several renderers but each runtime once.

### The Vite plugin

The SDK's Vite integration grows out of today's `rendererConfig`
(`packages/renderers/sdk/src/vite.ts`, `vite-entry.ts`) into a plugin a team
adds to its own Vite config:

```ts
// vite.config.ts
import {defineConfig} from 'vite'
import {projectionsRenderer} from '@githubnext/projections-sdk/vite'
export default defineConfig({
  plugins: [projectionsRenderer({view: 'src/view.tsx', runtime: 'react'})],
})
```

- **Builds** treat what the runtime supplies as external and read it from the
  runtime's globals, write the output layout above, and copy the runtimes they
  were built against (the SDK package ships them) into `runtimes/`.
  `runtime: 'none'` writes a self-contained `index.html`, as `rendererConfig`
  does today.
- **The dev server** is the team's own `vite`: the plugin serves the renderer
  with hot updates and records its URL, as `rendererDevServerPlugin` does today
  (`node_modules/.projections/renderer-dev-server.json`). In development it
  serves the SDK from the installed package rather than the runtime, so nothing
  changes for authors.
- The view or entry, JSX settings, stylesheets and capabilities are the plugin's
  options, in the team's config, where its dev server reads them too.

The manifest's fields stay in the package's `renderer.json`, which the plugin
reads, so the CLI and the build agree on them without running the config.

**Other bundlers** build against the runtime by the same contract, which the SDK
documents and exports as data (`rendererRuntimeGlobals`): each module the
runtime supplies is external and read from the global the runtime defines for
it, and the output layout and built `renderer.json` are as above. An esbuild
example is part of the [conformance](#conformance) suite.

### Versions

Each runtime is identified exactly, by the digest of its script. A build names
the runtimes it was built against by digest (and, for people, the SDK version),
or none for `runtime: "none"`. A host composes a build only with exactly those
runtimes:

- The output carries a copy of each runtime it names, so a host never needs a
  runtime of its own, and the CLI's version and the team's SDK version are free
  to differ.
- A document or artifact that carries a build carries its runtimes too, each
  once.
- A host never links a build against a runtime it wasn't built for.
- A `none` build names nothing and composes with nothing.

That makes compatibility between a renderer and a host what it is today for a
committed bundle: the [frame protocol](../contracts/renderer-frames.md)
(`projections: 0`), which hosts already validate strictly and keep compatible.
No runtime ABI needs a promise.

The alternative, a versioned runtime API that builds against SDK _X_ run on a
host's SDK _Y_ when compatible, would let a host reuse its own runtimes and drop
the copies from outputs and artifacts. Before 1.0 the kit's API changes between
most releases, so such a version would change nearly every release or promise
compatibility we don't test. Revisit it at 1.0.

### How each surface supplies it

| Surface                                             | Where the runtimes come from | How the frame gets its document                                                              |
| --------------------------------------------------- | ---------------------------- | -------------------------------------------------------------------------------------------- |
| The viewer, Inspector and VS Code (the CLI service) | The output                   | Composed by the service and served at `/custom-renderers/…` with `RENDERER_CSP`, as today    |
| The team's dev server                               | The installed SDK, as today  | Served by the dev server, under the development policy, with `--trust`                       |
| `--png`, `--apng`, the `screenshot` tool, `check`   | The output                   | The same composed document                                                                   |
| `--html`                                            | Embedded in the page, once   | Composed in the page into the `blob:` documents it already uses                              |
| `--pr-artifact`                                     | Embedded in the page, once   | Composed in the page into `srcdoc` frames, as built-ins are                                  |
| CI consumers (compare)                              | The base push run's artifact | Composed by the CLI that compares, from the runtimes the artifact carries                    |
| Hosted views                                        | The base push run's artifact | Composed in the browser, in a frame under `RENDERER_CSP` (see [Hosted views](#hosted-views)) |

### Distributed renderers

Anything viewed without the CLI that composed it gets one self-contained
document. `projections renderer pack <id> --out DIR` composes an output and its
runtimes into one `index.html`, plus `renderer.json` and notices, which is the
shape `{bundle}` reads; it concatenates, so it needs no bundler. A published
renderer package ships that, or builds with `runtime: 'none'`. `--html`,
`--pr-artifact`, Pages and saved documents embed a build and its runtimes when
they're written.

### Types and authoring

An author keeps `@githubnext/projections-sdk` as a development dependency for
its types, the Vite plugin, the workbench and `npm test`, and `check` and
`doctor` keep warning when its version differs from the CLI's.

## Renderers in CI artifacts

### The producer: the renderer is just another built output

The root Action already projects the commit its job checked out, and it runs
last, after the job's install, build and tests. So a renderer's output is there
the way any build output an extractor reads is
([build outputs](../runner/execution.md#build-outputs)): the job's own build
wrote it (a step that runs `npm run build:renderer`, or the team's whole build),
or it's committed. The producer reads it and puts it in the artifact. This keeps
the invariant: a producer processes only its own commit
([AGENTS.md](../../AGENTS.md#invariants)).

When the output isn't there and the renderer declares `build`, the Action runs
`build.command` itself if the run has `trust: true`, as it runs a custom
extractor. Without trust, or without `build`, the renderer's entry is
`not-produced`, naming the output and the command, as a projection whose build
outputs weren't produced is (`BUILD_OUTPUTS_UNAVAILABLE`), and consumers draw
with the built-in renderer.

Packaging output that's already there reads files and needs no trust; whether
anything draws it is decided by consumers ([The grant](#the-grant)). This is the
path that matters for everything a reviewer sees: comments, the Artifacts tab
and hosted views draw what the producer packaged, never a build a consumer
makes.

### Artifact version 3

Renderers are new top-level data, and artifact schemas only grow by version, so
this is version 3. Version 2 readers reject it; as with v2, upgrade pinned
readers before the producer.

```json
{
  "format": "projections.artifact",
  "version": 3,
  "trust": true,
  "comparators": [{"path": "app/deps.comparator.yaml", "sha256": "<hex>", "bytes": 341}],
  "runtimes": [
    {"name": "sdk", "sha256": "<hex>", "bytes": 210000, "sdk": "0.9.0"},
    {"name": "react", "sha256": "<hex>", "bytes": 400000, "sdk": "0.9.0"}
  ],
  "renderers": [
    {
      "path": ".github/projections/service-map/renderer",
      "status": "built",
      "inputs": "<hex>",
      "module": {"sha256": "<hex>", "bytes": 18234},
      "stylesheet": {"sha256": "<hex>", "bytes": 2210},
      "notices": {"sha256": "<hex>", "bytes": 912},
      "runtime": ["<sdk hex>", "<react hex>"],
      "manifest": {"format": "projections.renderer", "version": 0, "name": "service-map", "title": "Service map", "handles": []}
    },
    {"path": "tools/release-notes", "status": "built", "inputs": "<hex>", "document": {"sha256": "<hex>", "bytes": 41311}, "manifest": {"…": "…"}},
    {"path": ".github/projections/flags/renderer", "status": "not-produced", "inputs": "<hex>", "diagnostics": [{"severity": "error", "code": "RENDERER_OUTPUT_UNAVAILABLE", "path": "", "message": "…"}]}
  ],
  "projections": [
    {"id": "service-map", "status": "extracted", "path": "projections/service-map.json", "sha256": "<hex>", "renderer": ".github/projections/service-map/renderer"}
  ]
}
```

- A projection references its renderer by resolved repository path, as it
  references its comparator.
- An entry is `built` (a build against runtimes, or a self-contained
  `document`), `not-produced` (no output, and no build that may run), or `error`
  (the build ran and failed, or the output is invalid), with bounded
  diagnostics.
- Files are stored by the SHA-256 of their bytes, each distinct one once:
  `renderers/<sha256>.js`, `renderers/<sha256>.css`, `renderers/<sha256>.html`,
  `notices/<sha256>.txt` and `runtimes/<sha256>.js`. Every file is listed, as
  every file is today.
- `inputs` is the digest of the renderer's `sources` at the projected commit, as
  Git tree and blob IDs. By default that's the whole package, with its output
  left out only when `build` declares it, since only then is the output
  generated; a raw HTML renderer's file and committed output are its sources. It
  changes only when the renderer's sources change, so comparing the base's and
  the head's tells a consumer that a pull request changed the renderer, however
  each side's build happened to come out.
- `runtime` lists the digests of the runtimes the build was built against, in
  the order a frame loads them; it's empty for a self-contained document. The
  artifact carries only the runtimes its builds name, each once.
- `manifest` is the manifest the host reads, so a consumer can check `accepts`,
  comparison modes and `nests` without loading code.
- Limits join the `writer` profile (decided; see [Limits](#limits-decided)),
  each distinct file counted once toward `files` and `totalBytes`. A destination
  that accepts less says so in its profile, which the Action's
  `artifact-profile` input already checks.

### Consumers: the base push run supplies the renderer

For a pull request, compare already reads two artifacts: the pull request run's
(its merge commit) and the base branch's push run's (the commit that merge
merges into). The renderer comes from the second, as the comparator does. It
never comes from the pull request's artifact: a fork's run uploads whatever the
fork's workflow wants, and even a same-repository pull request would be choosing
how its own changes are drawn
([Layer 5](../guides/security.md#layer-5-artifacts-are-verified-before-theyre-shown)).

Which renderer draws, case by case:

| Case                                                                                     | Draws with                                      | The comment and page say                                                                        |
| ---------------------------------------------------------------------------------------- | ----------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| The base packaged the renderer, its run had `trust: true`, and it accepts the extraction | The base's renderer                             | Its title, as every host labels the active renderer                                             |
| The pull request changes the renderer (`inputs` differ)                                  | The base's renderer                             | That the pull request changes the renderer, which draws once merged; `--trust` shows it locally |
| The pull request adds a custom renderer (the base names none)                            | The built-in renderer for the schema            | The same, for a new renderer                                                                    |
| The base's renderer is `not-produced` or `error`                                         | The built-in renderer                           | That the base's renderer wasn't built, with its first diagnostic                                |
| The base's renderer doesn't accept the head's extraction                                 | The built-in renderer                           | What the renderer accepts, as hosts say today                                                   |
| The base run had `trust: false`                                                          | The built-in renderer                           | That the base run didn't grant trust (see [The grant](#the-grant))                              |
| The base artifact is v0 to v2                                                            | The built-in renderer                           | Nothing new: that version carries no renderers                                                  |
| A file is missing or its digest doesn't match                                            | The built-in renderer, for that projection only | That the renderer failed verification                                                           |
| The page or image would exceed a limit with the renderer                                 | The built-in renderer                           | That the custom renderer made the page too large                                                |

A comparator works the other way: a missing comparator is an error, because
substituting another judges differently. A built-in renderer draws the same
comparison, so falling back is safe and only needs saying. It never falls back
to the head's renderer.

Locally, `projections compare --remote --trust` draws with the renderer the
checkout builds, as any local comparison does. Given only artifact directories
(`--before-extraction`, `--after-extraction`), it draws with the base artifact's
renderer under `--trust`.

A head shown alone (the pull request changes the projection's definition) is
drawn by the base's renderer when it accepts the extraction, and by the built-in
one otherwise. That matches `--side`, where "a pull request's head is drawn by
the base's renderer" ([commands, images](../runner/commands.md)).

### The grant

Drawing is still running repository code, so someone has to have granted trust.
On a shared surface the person looking can't grant trust for the repository's
code, and shouldn't have to. The grant (decided) is the repository's own: **the
base branch's push run had `trust: true`**, recorded in its manifest's `trust`
field and verified as the rest of the manifest is.

- It's made by the maintainers, in the workflow on the base branch, which a pull
  request can't change: `workflow_run` runs the default branch's workflow, and
  the push run ran the base branch's.
- It's already the grant for that commit's extractors; "one grant covers a
  projection's extractor and renderer" is the existing rule
  ([trust contract](../contracts.md#trust)).
- It's established by GitHub: the run's event, branch, repository and commit,
  which consumers already verify, not by `refs/remotes/origin/HEAD` or by what
  `origin` happens to be. That answers the objections that retired the earlier
  default-branch exception
  ([renderer trust, a subtle guarantee](renderer-trust.md#why-we-simplified)).

Drawing is the default (decided). Custom renderers are the norm, so no consumer
asks anyone to opt in: the comment's images, the `--html` viewers, the Artifacts
tab page and hosted views all draw the base's renderer whenever the grant
exists. What a consumer adds is an off switch: the pull request workflow's and
compare command's `custom-renderers` input (default `true`; `false` always draws
built-ins), and the built-in switch on every view.

Local surfaces keep the same stance within the existing trust rule: the viewer,
VS Code, images and `check` draw a custom renderer by default whenever trust is
granted (`--trust`, or a trusted workspace in VS Code, which passes it). They
still need that grant on every revision, because locally the person running the
CLI is the one granting.

This brings back an exception, in the form
[renderer trust](renderer-trust.md#when-to-bring-an-exception-back) asked for:
it's decided lazily, per drawn projection, from data already in hand; it runs no
Git; and its conditions are visible in the artifact. It combines options (a),
provenance (here from CI rather than Git), and (d), per-host policy (the
consumer's switch).

Alternatives considered:

- **A renderer-only producer input** (`renderers: true`) instead of reusing
  `trust`, for a repository that pairs built-in extractors with a custom
  renderer and doesn't want `trust: true` on its push runs. Cheap to add later;
  it would be a second grant to explain.
- **No grant: any merged renderer draws.** Simpler, and the base push run is
  merged code either way. But it would draw code in readers' browsers that no
  one ever trusted with `--trust` or `trust: true`, which the trust contract
  rules out.
- **Pinned digests** (option (c) in
  [renderer trust](renderer-trust.md#c-a-pinned-or-signed-digest)). Robust, but
  every rebuild changes the digest, including one with a new SDK version.

### The comment's images

Compare draws each changed projection light and dark in a headless browser with
the browser's own sandbox on. With this design it draws with the renderer the
table above picks, composed with the runtimes the base artifact's entry names.
The compare job holds no write token, and only its first step gets a token at
all ([pull request comments](../setup/pull-request-comments.md)), so a renderer
running there reaches no credential; it does run on a runner with network
access, the same exposure as the producer's own snapshots with `trust: true`
today.

### The Artifacts tab page

`--pr-artifact` embeds the renderer's build and runtimes, composed into the
`srcdoc` frame it already uses for built-ins. The page's constraints apply to
the renderer:

- **No WebAssembly, Workers or `blob:` frames.** Kit renderers work there
  already: the kit's graph layout runs in the document when it can't start a
  Worker (`packages/renderers/kit/src/engine/browser.ts`). A renderer that uses
  WebAssembly or Workers of its own fails to draw there; the page falls back to
  its still and change list, as it does when scripts don't run. The renderer
  checks gain a constrained profile (no Worker, no WebAssembly, `srcdoc`) so
  `check` says so before CI does.
- **1 MiB.** (GitHub lowered its limit from 16 MiB on December 30, 2026; the CLI
  and the artifact command both take it from the artifact contract's
  `pullRequestArtifact.maxBytes`.) The runtimes and build are gzipped and
  base64'd as the page's other parts are. The
  [size spike](#size-spike-pull-request-artifact-pages) below put real custom
  bundles into real pages when the limit was 16 MiB, and before a page carried
  only the built-in renderers a custom one nests: with one, a page was then 8.0
  to 9.8 MB, about half that limit. Pages are smaller now but still over 1 MiB
  (self-code-breakdown's was 3.2 MB on December 31, 2026). The encoded page's
  size is what decides: if a page would exceed the limit with the renderer and
  fit without it, compare writes it with the built-in renderer, rather than
  skipping the projection, and the page says so in its info banner, since the
  reader is looking at a degraded result. A page over the limit either way keeps
  its renderer, and the CLI warns that GitHub won't take it: leaving the
  renderer out wouldn't get it published. The banner names the renderer and
  gives its size against the limit, and says what to do, for example: "The
  custom renderer Service map (0.9 MiB) would make this page 1.3 MiB, over
  GitHub's 1 MiB limit for an artifact. To view it with the renderer, run
  projections show --from service-map.json --trust --html service-map.html on
  the comparison the page was made from (in CI, comparisons/service-map.json in
  the workflow run's artifact), then open the page it writes. It draws with the
  renderer at the comparison's base commit and runs none of the pull request's
  code. Showing the built-in Graph renderer instead." The comment's images say
  the same in one line. Nothing else about the renderer goes in the banner: a
  page drawn with the custom renderer as expected shows only its usual label.
- **Embedded as `srcdoc`.** The `--html` page loads a custom renderer from a
  `blob:` URL (`mountExport`, `packages/host/inspector/src/export/page.ts`),
  which GitHub's preview blocks, so on a `--pr-artifact` page the custom
  renderer goes into a `srcdoc` frame, as the built-ins do.
- **Notices.** The page's notices gain the build's own, as `--html` does for a
  custom renderer today (`packages/cli/src/html_export.rs`, `notices`).

The page is published by the artifact command from what compare wrote, so the
security rules on that page don't change: compare runs in `workflow_run`, never
in the pull request's run.

#### Size spike: pull request artifact pages

Measured on 2026-12-17. The pages are the two `--pr-artifact` pages from this
repository's own pull request workflow (run 50167752242), for
`self-code-breakdown` and `self-topology`. A page with a custom renderer carries
every built-in renderer, not only the one for the schema, because a custom
renderer may ask for any of them (`requestDocument`; `needed` in
`packages/cli/src/html_export.rs`). So each page was rebuilt the way the CLI's
export builds one with a custom renderer: the renderer catalog and documents,
and the notices, taken from the 0.8.0 CLI's own `--html` export of
`self-code-breakdown`'s comparison with its custom renderer, and each custom
bundle's `index.html` gzipped at the best level and base64'd into the page
(`custom`), its notices appended. "Packed" is that encoding.

What every page holds whatever it draws:

| Part                                                             | Size    |
| ---------------------------------------------------------------- | ------- |
| Page script (`export/page.js`, inline)                           | 1.73 MB |
| Engine as JavaScript, packed (1.45 MB raw)                       | 0.54 MB |
| Other page scripts, stylesheet and notices                       | 0.28 MB |
| Built-in renderers: only the schema's `graph` (2.66 MB raw)      | 1.15 MB |
| Built-in renderers: all 11, with a custom renderer (11.1 MB raw) | 5.32 MB |

So a page is 3.70 MB before its content with built-ins only, and 7.87 MB with a
custom renderer. Today, `self-code-breakdown`'s page is 3.73 MB (22.2% of
GitHub's 16 MiB, 16,777,216 bytes) and `self-topology`'s, with a 1.05 MB
comparison and two stills, 4.47 MB (26.6%).

With each custom bundle:

| Custom bundle                                                       | Raw     | Packed  | `self-code-breakdown` page | `self-topology` page |
| ------------------------------------------------------------------- | ------- | ------- | -------------------------- | -------------------- |
| `examples/renderers/minimal`, plain DOM on the SDK, built today     | 0.27 MB | 0.10 MB | 8.01 MB (47.7%)            | 8.75 MB (52.1%)      |
| A demo request-flow renderer (kit, React), committed                | 0.37 MB | 0.15 MB | 8.05 MB (48.0%)            | 8.79 MB (52.4%)      |
| `self-code-breakdown`'s own renderer (kit, React, graph), committed | 0.84 MB | 0.41 MB | 8.31 MB (49.5%)            | 9.05 MB (53.9%)      |
| The built-in `graph` renderer, as a heavy stand-in                  | 2.66 MB | 1.15 MB | 9.05 MB (54.0%)            | 9.79 MB (58.4%)      |

What it says:

- **Custom renderers fit, with about half the page left.** The real case,
  `self-code-breakdown`'s page with its own renderer, is 8.31 MB. Even the heavy
  stand-in leaves 7 MB for the comparison and stills.
- **The built-ins a custom renderer brings are most of the growth.** They add
  4.17 MB to every such page; the custom bundle adds 0.10 to 1.15 MB. On a pull
  request artifact page, carrying only the built-in for the schema (the switch's
  fallback) plus any a custom renderer declares it nests would give that back.
  That's a manifest addition to design with the implementation (proposed, not
  decided); until then the page carries them all.
- **Packing ratios are samples, not bounds.** These bundles packed to 0.37 to
  0.49 of their raw size, but inline images and fonts compress much less, and
  base64 alone is 1.33 times raw. So no per-file limit guarantees a page fits:
  compare measures the encoded page, and that check decides.
- **Built-ins are the bigger lever.** The built-ins are 11.1 MB raw; moving them
  onto the shared runtime (phase 5) would shrink every page more than custom
  renderers grow them.

#### Limits (decided)

Decided on 2026-12-17 from the spike above; they apply to a renderer's output
however it was built. The per-file limits bound what a build, runtime or bundle
may hold; they're guards, not a promise that a page fits. What decides whether a
page carries the custom renderer is its encoded size against GitHub's limit,
measured when compare writes it.

| What                                         | Limit                                 | Why                                                                                                                                                               |
| -------------------------------------------- | ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A renderer's build (its module and CSS, raw) | 4 MiB                                 | 5 times the largest real custom bundle and 1.5 times the largest built-in renderer                                                                                |
| Each shared runtime (raw)                    | 2 MiB                                 | A whole SDK-only renderer is 0.27 MB and a React kit renderer 0.84 MB, runtime included. It's Projections' own code, so the limit guards against a broken release |
| A self-contained document (raw)              | 8 MiB                                 | Room for a bundle with its own framework and assets; at the sampled ratios about 4 MB packed, though only the page check is authoritative                         |
| A pull request artifact page                 | 1 MiB, GitHub's limit                 | Compare measures the encoded page with the custom renderer; over the limit and under it without, it draws with the built-in renderer and says so in the banner    |
| An artifact (`writer` profile)               | The existing `files` and `totalBytes` | Each distinct build, runtime and self-contained document counts once                                                                                              |

These are the package's constants, with a comment each, when they're built.

### Fork pull requests

The base push run is never a fork's, so a fork's pull request is drawn by the
base's renderer exactly as a same-repository one is, with nothing from the fork
running anywhere but its own `pull_request` run. This gives back what
[renderer trust](renderer-trust.md#what-we-gave-up) gave up for forks, without
`trust: true` on the fork's run.

## Hosted views

Hosted views are separate services built on the published artifact contract;
none is part of this repository
([Layer 6](../guides/security.md#layer-6-nothing-from-a-pull-request-runs-in-a-hosted-view)).
This is what any of them needs to draw a repository's renderer.

### What the reader trusts

When a repository's renderer runs in a reader's browser, the reader relies on:

- **The repository's maintainers,** who merged that renderer and granted trust
  to its commit's code. What it could misuse is the repository's own data, which
  the reader can already read, and which those maintainers could leak in many
  other ways.
- **The frame sandbox,** for everything that isn't the repository's: the
  reader's session, cookies and storage, the host page, other origins and their
  machine. The renderer gets an opaque origin, no fetches, no forms, no
  top-level navigation. It can still reach the network through WebRTC (see
  [Sandbox gaps](#sandbox-gaps)), which is the repository's data again.

What it can't rely on the sandbox for is the renderer's honesty: a renderer can
draw a change smaller than it is
([renderer trust, misleading renderers](renderer-trust.md#what-a-renderer-can-do)).
A pull request can't exploit that, because only the base's renderer draws.

So readers don't opt in (decided); instead there's a visible label, always:
which renderer drew ("Drawn by this repository's renderer, Service map, as
merged at `abc1234`") and a one-click switch to the built-in view, which hosts
already keep available ([domain model](../models/domain-model.md)).

### What a hosted view must do

- Draw only a renderer from a **verified base push artifact**: the base branch's
  push run in the same repository, never a fork's, whose manifest passes every
  existing check and records `trust: true`.
- Verify each renderer file's size and SHA-256 against its entry, and compose it
  only with the runtimes its entry names, from the same artifact.
- Run it in `<iframe sandbox="allow-scripts">`, never with `allow-same-origin`,
  under `RENDERER_CSP`. A `srcdoc` frame inherits its embedder's policy, so a
  `srcdoc` renderer must be embedded by a document that itself runs under
  `RENDERER_CSP` (a sandboxed frame served with that header), never directly by
  the view's page.
- Embed renderer frames from a page whose `frame-src` doesn't admit remote
  origins, so a frame navigating itself can't load another site in the view (see
  [Sandbox gaps](#sandbox-gaps)).
- Respect the repository's choice: draw nothing custom when the artifact has no
  renderer or the base run had no trust, and offer the built-in switch always.
- Publish its own artifact profile with renderer limits, so the Action refuses
  an artifact it would reject.

The contract's "hosted views never load artifact-supplied code" becomes:
**nothing from a pull request runs in a hosted view; a repository's merged
renderer may draw, sandboxed, when the base branch's run granted trust.**
Comparator files stay data.

## Sandbox gaps

Three ways out of a renderer frame weren't covered by tests: navigating itself,
WebRTC, and DNS prefetching. `packages/cli/browser/sandbox-gaps.spec.ts` now
tries each from a drawn renderer's frame in the viewer, the `--html` page and
the pull request artifact page (in GitHub's preview policy), in Chromium and
WebKit. What it measured:

- **Navigating itself** to a remote origin is refused on every surface in both
  browsers, and so are navigating the page and opening a window. The viewer and
  the Inspector admit loopback origins in `frame-src`, for a renderer's
  development server, so a frame there can navigate to another local server.
- **WebRTC** works in both browsers: a STUN request leaves the frame.
- **Connection hints:** a `preconnect` link opens a connection in WebKit, not in
  Chromium. Renderer responses now send `X-DNS-Prefetch-Control: off`. A name
  lookup itself isn't observable from a browser test.

The spec records what each browser allows, so a change in browsers fails it.

**The design doesn't depend on closing them.** Every renderer it draws was
merged and granted trust by the repository's maintainers, and the data it could
leak through them is that repository's. That is the same bargain as running a
trusted extractor in CI. Closing them would matter for drawing code nobody
granted, such as a pull request's renderer, which this design rules out.

They're still worth hardening, as defence in depth, before hosted views draw
custom renderers:

- **Self-navigation.** A frame's navigation is checked against its embedder's
  `frame-src`. Hosts that embed renderers should admit no remote origin there. A
  hosted view's own browser tests should show the same for its frame.
- **WebRTC.** No content security policy directive browsers ship blocks it.
- **Connection hints.** Renderer response headers turn DNS prefetching off where
  browsers honour it. Nothing turns `preconnect` off in WebKit.

## Migration and `check`

Dropping committed `dist/` as a requirement is a breaking change, which is
acceptable before 1.0. So is replacing #1302's build fields.

- **#1302's declared build is replaced.** The package's `renderer.json` keeps
  the manifest's fields and gains `output` or `build: {command, output}`; its
  `runtime`, `view`, `entry`, `jsx`, `styles` and `capabilities` move back into
  the Vite plugin's options, in the team's Vite config.
  `renderer-source/v0.json` and the SDK's `parseRendererSource` change with
  them, in a follow-up code PR.
- `projections init --renderer custom` scaffolds a React kit renderer: a
  `renderer.json` with
  `build: {"command": ["npm", "run", "build"], "output": "dist"}`, a Vite config
  with the plugin and `runtime: 'react'`, and `dist/` ignored. A plain DOM
  renderer starts, as today, from a copy of `examples/renderers/minimal`, with
  `runtime: 'sdk'`.
- `projections migrate` converts a `{bundle: "<dir>/dist"}` definition into
  `{source: "<dir>"}`, filling the package's `renderer.json` from the committed
  `dist/renderer.json`, with `build` when the package has a `build` script and
  `output: "dist"` otherwise. It doesn't delete `dist/`. With `build`, which
  regenerates it, it says the committed copy can go; with `output`, the
  committed `dist/` is the renderer, so it stays.
- `check` validates the package's `renderer.json` and its output's manifest
  without trust. With `--trust` it runs `build.command` when the output is
  missing or older than its `sources`, then runs the renderer checks, which gain
  the constrained Artifacts tab profile. Its stale-bundle rule applies to
  `output` without `build`.
- `doctor` reports each renderer's source, its command, whether its output is
  there, and the runtimes it names.
- The VS Code extension and the viewer run `build.command` through
  `renderer_builds` where they run npm scripts today, or load from the team's
  dev server.
- Docs to update: [first projection](../setup/first-projection.md),
  [create a projection](../agents/create-projection.md),
  [develop a renderer](../guides/develop-a-renderer.md),
  [declare a renderer's build](../guides/renderer-source.md),
  [definitions](../contracts/definitions.md),
  [renderer frames](../contracts/renderer-frames.md),
  [CI artifacts](../contracts/saved-documents.md#ci-artifacts),
  [pull request comments](../setup/pull-request-comments.md), the pull request
  artifacts page, [security](../guides/security.md) Layers 4 to 6,
  [how it works](../guides/how-it-works.md#trust), the
  [trust contract](../contracts.md#trust) and the skill
  (`packages/cli/templates/SKILL.md`).

This repository's `built-ins` self-projection can then use its own table
renderer without committed output instead of the built-in `api` renderer (#996).

### Conformance

"Any framework, or none" holds only if something checks it. This repository's CI
builds these renderers with their own commands and runs each through the
renderer harness, including the constrained Artifacts tab profile:

- the React scaffold from `projections init --renderer custom` (the Vite plugin,
  `react`);
- [`examples/renderers/minimal`](../../examples/renderers/minimal), plain DOM
  code on the SDK (the Vite plugin, `sdk`);
- a small Preact renderer (the Vite plugin, `sdk`, Preact bundled);
- a renderer built with esbuild against the documented runtime contract (`sdk`);
- the minimal renderer built self-contained (`none`);
- a raw HTML renderer with `output: "index.html"` and no build.

Each must draw with `--trust` and pass the checks every built-in passes; the
harness checks that an `sdk` or `none` frame loads no React. A build whose
command fails must fall back to the built-in renderer with the command's output.

## Phasing

1. **`output` and `build` locally** (#996, the smallest useful slice): the
   package's `renderer.json` with `output` or `build: {command, output}`
   (replacing #1302's build fields), `{source}`, `renderer_builds` running
   `build.command` under trust, `check`, `doctor`, `init`, `migrate`, docs.
   Trust rules unchanged. Everyone who views a repository stops needing its
   committed output.
2. **The runtime and the plugin:** the `sdk` and `react` runtimes in the SDK
   package, the Vite plugin's runtime builds and output layout, the
   other-bundler contract, hosts composing builds with their runtimes, `pack`,
   and the [conformance renderers](#conformance).
3. **Renderers in CI artifacts:** artifact version 3, the producer packaging
   outputs (and running `build` under `trust: true`), compare drawing the base's
   renderer for the comment's images, `--html` and `--pr-artifact`, the
   `custom-renderers` switch, the constrained check profile, and the trust
   contract's new wording for consumers. The same pull request updates the pull
   request artifacts page, `docs/setup/pull-request-artifacts.md`
   ([#1242](https://github.com/githubnext/projections/pull/1242)), whose "Custom
   renderers" bullet under "What's left out" and the matching sentence in "What
   a reader sees" change to say the page draws with the base's renderer when the
   base run granted trust, and with the built-in one otherwise, with the label
   and switch.
4. **Hosted views:** the requirements above, the sandbox-gap tests, and the
   contract's Layer 6 rewrite.
5. **Later:** built-in renderers on the shared runtime (the CLI embeds about a
   dozen bundles that each carry their own React and kit), and a versioned
   runtime API at 1.0.

Phase 3 doesn't depend on phase 2: a self-contained output can travel in
artifacts first.

## Considered and rejected: an embedded bundler

The first revision of this design had the CLI build renderers from source
itself, with a bundler linked into its binary (Rolldown, or Oxc and Lightning
CSS), from build declarations in `renderer.json` (entry, JSX settings,
stylesheets). It would have needed no install and no trust to build. The
project's owner rejected it on 2026-12-18:

- **Dev-server parity.** A team with a dev server wants the build that draws to
  behave exactly as its dev server does, and that dev server is Vite (or the
  team's own), not ours.
- **Duplicate tooling.** Web teams already have a bundler; shipping another, 10
  MB or more of it, in the CLI is odd.
- **One bundler doesn't fit everyone,** and build configuration managed
  separately from the team's own (declarations in `renderer.json` beside a Vite
  config) is a smell that drifts.
- **Some renderers have nothing to bundle:** raw HTML.
- **Building without trust bought little.** Running a renderer always needs
  trust, so a trust-free build only let `check` report compile errors and the
  producer package a renderer nobody could draw without trust anyway.

The measurements behind it stay as evidence.

### Bundler spike: Rolldown

Measured on 2026-12-17 with Rolldown 1.5.1's Rust crates in a small standalone
program (no plugins, IIFE output, minified, `NODE_ENV` defined as `production`),
on an Apple-silicon Mac, against renderers in this repository:

| Renderer                                             | What the build holds                       | Output | Time                |
| ---------------------------------------------------- | ------------------------------------------ | ------ | ------------------- |
| `examples/renderers/minimal`, `runtime: "none"`      | Its code and the SDK                       | 276 KB | 220 ms (3.2 s cold) |
| `examples/renderers/minimal`, `runtime: "sdk"`       | Its code only; the SDK external            | 3.8 KB | 5 ms                |
| `self-code-breakdown`'s renderer, `runtime: "react"` | Its code only; React, kit and SDK external | 9.1 KB | 9 ms                |
| `self-code-breakdown`'s renderer, `runtime: "none"`  | Everything                                 | Fails  |                     |

What it says:

- **The shared runtime does what it promises.** A kit renderer's own build is
  kilobytes and takes milliseconds; the self-contained minimal build matches
  Vite's (274 KB).
- **CSS needs its own path.** Rolldown has removed CSS bundling
  ([rolldown#4271](https://github.com/rolldown/rolldown/issues/4271)). The spike
  kept stylesheets out of the JavaScript graph; an embedded build would have
  collected them and bundled them with
  [Lightning CSS](https://lightningcss.dev).
- **`?raw` needs a loader.** The kit inlines ELK's worker as text
  (`elkjs/lib/elk-worker.min.js?raw`), so a `none` build that bundles the kit
  needs a small load hook for `?raw` imports. `sdk` and `react` builds don't
  meet it, since the kit is in the runtime.
- **Binary size, linked into the CLI.** Built with the CLI's release profile
  (fat LTO, one codegen unit, stripped) from the same commit, with and without a
  reachable Rolldown build, and without embedded assets: 22.1 MB without it,
  32.2 MB with it, so Rolldown adds 10.0 MB. The shipped macOS arm64 binary
  (0.8.0) is 48.2 MB, so it would be about 58 MB (+21%). Compressed with `xz` as
  releases are, it adds 2.9 MB (6.4 MB to 9.3 MB for the code), taking the 9.6
  MB download to about 12.4 MB (+30%). That's the main cost to weigh before
  adopting it.
- **Toolchain.** Rolldown 1.5.1's Oxc crates need rustc 1.98, newer than the
  pinned 1.97.1; the spike built with 1.99.1.

### Rolldown or Oxc and Lightning CSS, side by side

Measured on 2026-12-17, each linked into the CLI the same way: its release
profile (fat LTO, one codegen unit, stripped), the same commit (`98286d02`),
rustc 1.99.1, no embedded assets, with reachable calls so the linker keeps them.
Rolldown no longer bundles CSS, so the fair comparison is Rolldown and Lightning
CSS against Oxc and Lightning CSS; Rolldown alone is shown too. The Oxc build
resolves imports with `oxc_resolver`, transforms (TypeScript, JSX) and minifies
each module with Oxc, and bundles stylesheets with Lightning CSS.

|                                                  | CLI without either | Rolldown 1.5.1 and Lightning CSS                    | Oxc 0.163 and Lightning CSS                    | Rolldown 1.5.1 alone |
| ------------------------------------------------ | ------------------ | --------------------------------------------------- | ---------------------------------------------- | -------------------- |
| Binary                                           | 22.1 MB            | 34.8 MB (+12.6 MB)                                  | 27.6 MB (+5.5 MB)                              | 32.2 MB (+10.0 MB)   |
| Compressed with `xz`, as releases are            | 6.4 MB             | 9.9 MB (+3.4 MB)                                    | 7.9 MB (+1.5 MB)                               | 9.3 MB (+2.9 MB)     |
| The shipped macOS arm64 binary (48.2 MB) becomes |                    | about 61 MB (+26%)                                  | about 54 MB (+11%)                             | about 58 MB (+21%)   |
| Its 9.6 MB download becomes                      |                    | about 13.0 MB (+36%)                                | about 11.1 MB (+15%)                           | about 12.4 MB (+30%) |
| CLI release build                                | 4.6 min            | 8.5 min                                             | 7.5 min                                        | 7.1 min              |
| CSS                                              | –                  | Bundled and minified                                | Bundled and minified                           | Not bundled          |
| Linking modules into one program                 | –                  | Yes: scope hoisting, tree shaking, CommonJS interop | No: per-module output only; the linker is ours | Yes                  |
| Builds on the pinned rustc 1.97.1                | Yes                | 1.5.1 no (needs 1.98); 1.3.2 yes, see below         | 0.163 no (needs 1.98); 0.158 yes               | As the first column  |

Rolldown 1.3.2 (on Oxc 0.158) builds on rustc 1.97.1, with one pin:
`oxc_resolver` at 11.24.3, because 11.25.0 added fields that `rolldown_resolver`
1.3.2 doesn't set, and Cargo picks 11.25.0 by default. It was only built, not
run on renderers. Rolldown's crates make no semver promise, so pins like this
one come with it.

What the runtime case needs from each. With the SDK, kit and React supplied as
runtimes, a renderer's own build is a handful of its own modules plus any
third-party packages it imports. On the same two renderers:

- **Rolldown** links them into one IIFE: 3.8 KB in 5 ms (`minimal`, `sdk`) and
  9.1 KB in 9 ms (`self-code-breakdown`, `react`), ready to run.
- **Oxc and Lightning CSS** resolve, transform and minify those modules (5.5 KB
  in 5 ms and 3.5 KB in 2 ms, unlinked) and bundle the CSS (2.7 KB and 1.3 KB).
  Turning modules into one runnable program needs a linker of our own: a module
  registry that rewrites each module's imports and exports, with the runtimes'
  exports as globals. For the renderer's own ES modules that's small. It grows
  with third-party packages: CommonJS interop, and tree shaking (the unlinked,
  self-contained `minimal` sums to 428 KB of modules, against Rolldown's
  tree-shaken 276 KB).

So the trade is about 7.1 MB of binary (1.9 MB of download) against owning a
linker. If renderers mostly import only what the runtimes supply, Oxc's
per-module path and a small linker cover them; renderers with their own
CommonJS-heavy packages are where Rolldown earns its size.

## Decided

The project's owner settled these on 2026-12-16 unless marked.

1. **No embedded bundler** (2026-12-18). A renderer's output comes from `output`
   or from `build: {command, output}`, run by the team's toolchain; the SDK's
   Vite plugin supplies the runtime and works with the team's dev server. See
   [Considered and rejected](#considered-and-rejected-an-embedded-bundler). This
   replaces two earlier decisions: that building is trust-free, and that
   Rolldown is the bundler to start with.
2. **Building runs the team's code, so it needs trust** (2026-12-18), the same
   rule as a custom extractor or an extension.
3. **The base push run's `trust: true` is the grant** that lets a renderer draw
   in CI and on any consumer of its artifact.
4. **Custom renderers draw by default, everywhere.** Custom renderers are the
   norm, not an opt-in. The pull request workflow defaults
   `custom-renderers: true`, and every surface draws the repository's renderer
   whenever the grant exists, with a switch back to the built-in one.
5. **No per-reader opt-in.** Every view labels which renderer drew it and offers
   the built-in switch.
6. **Exact runtimes, no compatibility promise until 1.0** (a coordinator
   decision; the owner had no strong preference). Runtimes are optional
   (`react`, `sdk` or `none`). A build names the exact digest of each runtime it
   was built against and carries a copy, and every artifact or document that
   carries a build carries those runtimes.
7. **Committed output stays supported,** as `output` or `{bundle}`, unless
   supporting it gets messy; [Committed output](#committed-output) lists what
   messy would look like.
8. **Projections doesn't download things onto a user's machine** (a standing
   rule, 2026-12-17). Users and their CI jobs install what their projects need;
   the only things Projections downloads are its own CI artifacts (`--remote`).
   Any exception needs a very high bar. A renderer's build uses what the team
   installed.
9. **Size limits** (2026-12-17): see [Limits](#limits-decided).
10. **`nests`** ([#1316](https://github.com/githubnext/projections/pull/1316)):
    a pull request artifact page that carries a custom renderer carries only the
    built-in renderers it declares, besides the one for its schema.

## Still open

1. **Another revision's renderer, locally.** The CLI builds the working tree in
   place, with the checkout's install. Drawing an older revision's renderer, or
   both sides' in a local comparison, needs that revision built with its own
   dependencies installed, which a checkout of one revision doesn't have. Until
   then such a side draws with its CI artifact's renderer (`--remote`) when
   there is one, else with the built-in renderer and a note. It's the same
   problem as extensions' per-revision installs, the "Local comparisons across
   installs" question in
   [#1309](https://github.com/githubnext/projections/pull/1309), and should get
   one answer for both.
2. **The other-bundler contract's details:** the global each runtime module is
   read from, and whether the SDK also ships plugins for esbuild and Rollup or
   only documents the contract.
