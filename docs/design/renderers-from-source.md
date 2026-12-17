# Renderers from source, in artifacts and hosted views

Status: **proposed; design only.** Nothing here is built. It covers three
problems together because they share one answer:

1. A repository's own custom renderer has to be built and its output committed
   before the repository can see itself
   ([#996](https://github.com/githubnext/projections/issues/996)).
2. CI artifacts carry no renderer, so the pull request comment's images, the
   interactive viewers and the pull request's Artifacts tab draw every
   projection with the built-in renderer for its schema
   ([pull request comments](../setup/pull-request-comments.md)).
3. A hosted view of CI artifacts never loads a repository's renderer
   ([security architecture, Layer 6](../guides/security.md#layer-6-nothing-from-your-repository-runs-in-a-hosted-view)).

File references are to this repository at `60dce36a`.

## The recommendation in brief

- **Build from source, in the CLI.** A definition names a renderer's source
  directory (`"renderer": {"source": "renderer"}`) and the CLI builds it on
  demand with an embedded bundler, cached by the digest of what the build read.
  Nobody commits `dist/`.
- **Building is not running.** The embedded bundler reads files and runs none of
  the repository's code: no `vite.config.ts`, no plugins, no PostCSS config, no
  install scripts. So a build needs no trust, like a built-in extractor that
  only reads files. Running the built renderer is still repository code and
  still needs trust, on every surface, as today.
- **A shared runtime.** The CLI supplies the SDK, the kit and React. A
  renderer's build holds only its own code (and any third-party packages it
  imports), so it's kilobytes, not the ~600 KB every bundle carries today. The
  frame's content security policy admits no origin, so the host still puts the
  runtime inside each frame's document; what shrinks is what's stored, cached
  and shipped. A built renderer names the exact runtime it was linked against,
  so there is no compatibility promise to keep between versions.
- **CI ships renderers the way it ships comparators.** The producer builds the
  renderers of the commit it projected and puts them in its artifact (a new
  version, 3), content-addressed, beside one copy of the runtime. For a pull
  request, the **base branch's push run** supplies the renderer, as it supplies
  the comparator: only code already merged ever draws, and a pull request can't
  change how its own changes are drawn.
- **The grant is the repository's, recorded.** A consumer draws the base run's
  renderer only when that run had `trust: true`, which its manifest already
  records. That is the maintainers' trust grant for that commit's code, made in
  the workflow on the base branch and verified from GitHub, not inferred from
  local Git state. Any surface can still switch to the built-in renderer, and
  every surface labels which renderer drew.
- **Hosted views follow the same rule.** A hosted view may draw a repository's
  renderer from a verified base push artifact under the conditions in
  [Hosted views](#hosted-views). Nothing from a pull request ever runs in one.

The smallest useful slice is building from source locally (#996 alone); CI
artifacts and hosted views follow. See [Phasing](#phasing), and
[Open decisions](#open-decisions) for what the project's owner needs to decide.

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
([commands](../runner/commands.md)). Each bundle inlines its own React, kit and
SDK: a small renderer of a couple of kit `DataTable`s commits about 600 KB of
minified output (#996).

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
the page holds the engine as JavaScript and loads renderer frames as `srcdoc`
(`packages/cli/src/html_export/pr_artifact.rs`; CHANGELOG 0.8.0). Custom
renderers are left out.

## Goals and non-goals

Goals:

- A repository draws its projections with its own renderer straight from source,
  with no committed build output and no `npm install` unless the renderer
  imports third-party packages.
- Pull request comments, interactive viewers, the Artifacts tab and hosted views
  draw with the repository's merged renderer, forks included, without running
  anything from the pull request.
- One trust story across surfaces, consistent with "repository code needs
  explicit trust".

Non-goals:

- Drawing a pull request's own (unmerged) renderer on any shared surface.
- Making renderers safe to run without anyone's grant. The sandbox contains a
  renderer; it isn't a reason to run code nobody vouched for.
- Replacing Vite for authoring. `npm run dev`, the fixtures workbench and the
  Playwright checks keep using the SDK's Vite integration.

## Building from source

### A source renderer

A definition names the renderer's package directory instead of its output:

```json
"renderer": {"source": ".github/projections/service-map/renderer"}
```

The CLI needs to know what to build without running the package's
`vite.config.ts`, so the build's declarations move to data. The package's
`renderer.json` becomes the source of truth: the same `projections.renderer`
manifest the build writes today (`name`, `title`, `handles`, `comparisonModes`,
`accepts`, `nouns`), plus what `rendererConfig` takes today only as code:

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "service-map",
  "title": "Service map",
  "view": "src/view.tsx",
  "comparisonModes": ["diff", "side-by-side", "animated", "swipe"],
  "capabilities": {"drawsRelationships": true}
}
```

`view` (or `entry`, for a renderer that mounts itself) and `capabilities` are
new optional fields, an additive change to version 0; `view` and `entry` are the
same choice `RendererBuildOptions` offers. `rendererConfig` reads this file too,
so `npm run dev`, the workbench and `npm test` build exactly what the CLI
builds. The build writes the manifest hosts read, without the build-only fields.

`{bundle}` stays, for a renderer someone else built (see
[Distributed renderers](#distributed-renderers)) and as the escape hatch for a
renderer that needs its own build (Tailwind, a Vite plugin). It keeps today's
rules exactly.

### Does building run repository code?

With a bundler that runs the package's own build, yes: `vite.config.ts` is a
program, and so are Vite and Rollup plugins, PostCSS and Tailwind configs, Babel
plugins, and the install scripts `npm install` runs. That's why
`renderer_builds` needs `--trust`.

With an embedded bundler that only reads files, no. It reads:

- the TypeScript, JavaScript, JSX and CSS modules the entry reaches, and assets
  imported as text or data URLs (`?raw`, images, fonts);
- `package.json` (`exports`, `main`, `module`, `workspaces`) and `tsconfig.json`
  (`paths`, `jsx`) as data, to resolve imports;
- third-party packages already under `node_modules`, if the renderer imports
  any.

It transforms them (type stripping, JSX, CSS bundling, minification) with
Projections' own code, and never evaluates them. It doesn't read
`vite.config.*`, PostCSS, Tailwind or Babel configuration, doesn't load plugins,
and never installs. A feature that needs any of those is a reason to keep
`{bundle}`. The output is code, but code that only ever runs in a renderer
frame, under the same trust rule as any renderer.

So a build is like a built-in extractor that only reads files, and needs no
trust:

| Step                                            | Runs                                 | Needs trust                          |
| ----------------------------------------------- | ------------------------------------ | ------------------------------------ |
| Build a `source` renderer (embedded bundler)    | Projections' code, reading files     | Never                                |
| Build a `bundle` renderer (`npm run build`)     | Repository code (npm scripts, Vite)  | Always, as `renderer_builds` today   |
| Install a renderer's third-party packages       | Install scripts                      | Not the CLI's job; it never installs |
| Draw any custom renderer (`source` or `bundle`) | Repository code in a sandboxed frame | Always (see [The grant](#the-grant)) |

What this buys: `check` reports a renderer's compile and resolution errors
without `--trust`, and a CI producer can build and ship its renderers whether or
not its run has `trust: true`, so the artifact can say a pull request changed
its renderer even when nothing may draw it. Locally nothing changes for the
person: the CLI only builds when it's about to draw or check, and drawing still
needs `--trust`.

The build also has to keep its own promises, since it handles repository
content:

- **Inputs stay in the revision.** For a commit it reads from Git objects (the
  materialized tree), not the working tree; a symbolic link that resolves
  outside the checkout, or a module path that escapes it, is a build error.
  `node_modules` is the one exception, read only for third-party packages.
- **Bounded.** A file count, a total input size, an output size and a time limit
  (constants, with the numbers settled in the spike), each failing the build
  with what exceeded which limit.
- **Deterministic.** The same inputs and CLI give the same bytes, so a digest
  identifies a build and two producers agree.

### The bundler

The CLI is one native executable and must keep building and running without Node
for this, so the bundler is a library it links:

| Option                                                                                                                                | For                                                                                                                                                      | Against                                                                                                                                                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Rolldown](https://rolldown.rs) as Rust crates                                                                                        | Vite's own bundler, so output and resolution semantics match what authors run with `npm run dev`; handles `node_modules`, CommonJS interop, tree shaking | Its crates are published but [carry no semver, documentation or support](https://rolldown.rs/apis/rust-crates); pinned exactly, every update is ours to vet. Binary size to measure. CSS support is young |
| [Oxc](https://oxc.rs) (resolver, transformer, minifier) and [Lightning CSS](https://lightningcss.dev), with a small linker of our own | Stable, widely embedded crates; we own a small, auditable linker                                                                                         | The linker (module registry, CommonJS interop, no tree shaking at first) is ours to build and test; third-party packages bundle larger                                                                    |
| esbuild as a sidecar binary                                                                                                           | Mature                                                                                                                                                   | A second executable per platform to ship, sign and update                                                                                                                                                 |
| Vite through Node                                                                                                                     | Identical to today                                                                                                                                       | Needs Node and an installed SDK: the `npm install` this removes                                                                                                                                           |

**Recommendation:** spike Rolldown first, and fall back to Oxc and Lightning CSS
if it fails the bar. The bar: every built-in renderer and
`examples/renderers/minimal` built as `source` renderers pass the renderer
harness unchanged; the CLI grows by less than an agreed size; a small renderer
builds in well under a second cold.

### Third-party packages and workspaces

Imports of the SDK, kit and React resolve to the
[shared runtime](#the-shared-runtime), whatever is installed. Any other bare
import resolves from `node_modules` the usual way and is bundled into the
renderer's build, with its license in the build's notices, as
`rendererBundlePlugin` does today (`bundleNotices`). If it isn't installed, the
build fails naming the package and the directory to install it in. The CLI never
installs.

A repository that shares code between renderers keeps them in an npm workspace
([sharing code across renderers](../guides/develop-a-renderer.md#sharing-code-across-renderers)).
The bundler reads the root `package.json`'s `workspaces` to resolve a sibling
workspace package from source, so in-repository sharing needs no install either.

### The cache

The cache key is the digest of the build's inputs: every file the build read
(repository-relative path and bytes), the renderer's `renderer.json`, and the
CLI's version (which fixes the bundler and the runtime). A build records its
input list beside its output, so a later lookup checks the listed files rather
than rebuilding: for a commit, by comparing Git blob IDs without reading files;
for the working tree, by hashing them, as `renderer_builds` already scans
sources (`packages/cli/src/renderer_builds/sources.rs`).

Entries live in the per-user cache directory ([caches](../runner/caches.md)),
under `renderers/<key>/`: the module, its manifest, its notices and the input
list. Each commit draws with its own renderer, and two commits with the same
renderer sources share one entry.

### When a build fails

A failed build draws nothing new. The host falls back to the built-in renderer
for the schema, as it does without trust, and says the renderer couldn't be
built, with the bundler's first errors (file, line, message). `check` fails the
renderer step with the same errors. The VS Code extension and the viewer show
them where they show `renderer_builds` failures today (the Definition view's
Renderer row, Problems, the status line). It never falls back to an older build
of the same renderer: a stale renderer drawing new data is how a reader gets
misled.

## The shared runtime

### What it is

The runtime is the SDK, the kit (both halves and its CSS) and React, built once
per release into one script that exposes their public entry points to renderer
code. A renderer's build treats those imports as external and refers to the
runtime instead.

A renderer frame's policy grants no source, so a frame can't fetch the runtime
from anywhere. The host composes each frame's document from the runtime and the
renderer's build: one `<style>` for the kit, one for the renderer, one
`<script>` for each. The document a frame runs is the same size as today's
bundle. What shrinks is everything stored and shipped: no committed output, a
KB-sized cache entry, an artifact that carries the runtime once whatever the
number of renderers, and pages like `--html` that hold several renderers but one
runtime.

React-free renderers get the same runtime; the React they don't use costs load
time, not correctness. A second, React-free runtime is possible later if that
time matters.

### Versions

A renderer's build names the runtime it was linked against by digest (and, for
people, the SDK version). A host composes a build only with that runtime:

- The CLI builds with its own runtime and serves its own builds, so locally the
  two always match.
- A document or artifact that carries a build carries its runtime too, once.
- A host never links a build against a runtime it wasn't built for.

That makes compatibility between a renderer and a host what it is today for a
committed bundle: the [frame protocol](../contracts/renderer-frames.md)
(`projections: 0`), which hosts already validate strictly and keep compatible.
No runtime ABI needs a promise.

The alternative, a versioned runtime API that builds against SDK _X_ run on a
host's SDK _Y_ when compatible, would let a host reuse its own runtime and drop
the copy from artifacts. Before 1.0 the kit's API changes between most releases,
so such a version would change nearly every release or promise compatibility we
don't test. Revisit it at 1.0, when a hosted view could keep the runtimes of
supported versions and artifacts could leave them out.

### How each surface supplies it

| Surface                                                             | Where the runtime comes from               | How the frame gets its document                                                              |
| ------------------------------------------------------------------- | ------------------------------------------ | -------------------------------------------------------------------------------------------- |
| The viewer, Inspector and VS Code (the CLI service)                 | The CLI's own                              | Composed by the service and served at `/custom-renderers/…` with `RENDERER_CSP`, as today    |
| `--png`, `--apng`, the `screenshot` tool, `check`                   | The CLI's own                              | The same composed document                                                                   |
| `--html`                                                            | Embedded in the page, once                 | Composed in the page into the `blob:` documents it already uses                              |
| `--pr-artifact`                                                     | Embedded in the page, once                 | Composed in the page into `srcdoc` frames, as built-ins are                                  |
| Saved documents with `--projections DIR`, Pages, published packages | Inside a self-contained bundle (see below) | As a `bundle` today                                                                          |
| CI consumers (compare)                                              | The base push run's artifact               | Composed by the CLI that compares, from the artifact's runtime                               |
| Hosted views                                                        | The base push run's artifact               | Composed in the browser, in a frame under `RENDERER_CSP` (see [Hosted views](#hosted-views)) |

### Distributed renderers

Built output stays right for anything viewed without the CLI that built it. A
new `projections renderer build <id> --out DIR` writes a self-contained `bundle`
(runtime and build in one `index.html`, plus `renderer.json` and notices),
exactly the shape `{bundle}` reads. A published renderer package ships that.
`--html`, `--pr-artifact`, Pages and saved documents embed a build and its
runtime when they're written. `{bundle}` and these outputs are how a renderer
travels; `{source}` is how a repository draws itself.

### Types and authoring

The CLI's runtime is what draws, but an editor and `tsc` still need the SDK's
types, and the workbench and `npm test` still use the SDK's Vite integration. So
an author keeps `@githubnext/projections-sdk` as a development dependency, and
`check` and `doctor` keep warning when its version differs from the CLI's. What
goes away is the install for everyone else: teammates, reviewers, CI producers
and every consumer draw without it.

## Renderers in CI artifacts

### The producer builds its own commit's renderers

The root Action already projects the commit its job checked out. It also builds
every custom renderer the projected definitions name, with the CLI's embedded
bundler, and puts them in the artifact. This keeps the invariant: a producer
processes only its own commit, and only by reading it
([AGENTS.md](../../AGENTS.md#invariants)).

The build needs no trust, so it happens whether or not the run has
`trust: true`; whether anything draws it is decided by consumers. A renderer
that imports third-party packages builds only if the job installed them, which a
job that builds the application usually has. If not, its entry records the
failure.

A `{bundle}` renderer ships its committed `index.html` as it is.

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
  "runtimes": [{"sha256": "<hex>", "bytes": 612345, "sdk": "0.9.0"}],
  "renderers": [
    {
      "path": ".github/projections/service-map/renderer",
      "status": "built",
      "inputs": "<hex>",
      "module": {"sha256": "<hex>", "bytes": 18234},
      "notices": {"sha256": "<hex>", "bytes": 912},
      "runtime": "<hex>",
      "manifest": {"format": "projections.renderer", "version": 0, "name": "service-map", "title": "Service map", "handles": []}
    },
    {"path": "tools/flags-renderer/dist", "status": "prebuilt", "document": {"sha256": "<hex>", "bytes": 598311}, "manifest": {"…": "…"}},
    {"path": ".github/projections/flags/renderer", "status": "error", "inputs": "<hex>", "diagnostics": [{"severity": "error", "code": "RENDERER_BUILD", "path": "src/view.tsx", "message": "…"}]}
  ],
  "projections": [
    {"id": "service-map", "status": "extracted", "path": "projections/service-map.json", "sha256": "<hex>", "renderer": ".github/projections/service-map/renderer"}
  ]
}
```

- A projection references its renderer by resolved repository path, as it
  references its comparator.
- Files are stored by the SHA-256 of their bytes, each distinct one once:
  `renderers/<sha256>.js`, `notices/<sha256>.txt`, `runtimes/<sha256>.js` and,
  for a prebuilt bundle, `renderers/<sha256>.html`. Every file is listed, as
  every file is today.
- `inputs` is the digest of what the build read (the cache key without the CLI
  version). It changes only when the renderer's sources change, so comparing the
  base's and the head's tells a consumer that a pull request changed the
  renderer, whatever CLI versions built them.
- `manifest` is the built `renderer.json`, so a consumer can check `accepts` and
  comparison modes without loading code.
- Limits join the `writer` profile: a build, a runtime and a prebuilt document
  each up to a per-file cap (proposed 4 MiB, 4 MiB and 8 MiB), counted once
  toward `files` and `totalBytes`. A destination that accepts less says so in
  its profile, which the Action's `artifact-profile` input already checks.

### Consumers: the base push run supplies the renderer

For a pull request, compare already reads two artifacts: the pull request run's
(its merge commit) and the base branch's push run's (the commit that merge
merges into). The renderer comes from the second, as the comparator does. It
never comes from the pull request's artifact: a fork's run uploads whatever the
fork's workflow wants, and even a same-repository pull request would be choosing
how its own changes are drawn
([Layer 5](../guides/security.md#layer-5-artifacts-are-verified-before-theyre-shown)).

Which renderer draws, case by case:

| Case                                                                                  | Draws with                                      | The comment and page say                                                                        |
| ------------------------------------------------------------------------------------- | ----------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| The base built the renderer, its run had `trust: true`, and it accepts the extraction | The base's renderer                             | Its title, as every host labels the active renderer                                             |
| The pull request changes the renderer (`inputs` differ)                               | The base's renderer                             | That the pull request changes the renderer, which draws once merged; `--trust` shows it locally |
| The pull request adds a custom renderer (the base names none)                         | The built-in renderer for the schema            | The same, for a new renderer                                                                    |
| The base's build failed                                                               | The built-in renderer                           | That the base's renderer couldn't be built, with its first diagnostic                           |
| The base's renderer doesn't accept the head's extraction                              | The built-in renderer                           | What the renderer accepts, as hosts say today                                                   |
| The base run had `trust: false`                                                       | The built-in renderer                           | That the base run didn't grant trust (see [The grant](#the-grant))                              |
| The base artifact is v0 to v2                                                         | The built-in renderer                           | Nothing new: that version carries no renderers                                                  |
| A file is missing or its digest doesn't match                                         | The built-in renderer, for that projection only | That the renderer failed verification                                                           |
| The page or image would exceed a limit with the renderer                              | The built-in renderer                           | That the custom renderer made the page too large                                                |

A comparator works the other way: a missing comparator is an error, because
substituting another judges differently. A built-in renderer draws the same
comparison, so falling back is safe and only needs saying. It never falls back
to the head's renderer.

Locally, `projections compare --ci --trust` draws from source in the checkout,
as any local comparison does. Given only artifact directories
(`--before-extraction`, `--after-extraction`), it draws with the base artifact's
renderer under `--trust`.

A head shown alone (the pull request changes the projection's definition) is
drawn by the base's renderer when it accepts the extraction, and by the built-in
one otherwise. That matches `--side`, where "a pull request's head is drawn by
the base's renderer" ([commands, images](../runner/commands.md)).

### The grant

Drawing is still running repository code, so someone has to have granted trust.
On a shared surface the person looking can't grant trust for the repository's
code, and shouldn't have to. The grant this design uses is the repository's own:
**the base branch's push run had `trust: true`**, recorded in its manifest's
`trust` field and verified as the rest of the manifest is.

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

The consumer adds an off switch: the pull request workflow's and compare
command's `custom-renderers` input (default `true`; `false` always draws
built-ins). Hosted views offer the same switch per view.

Local surfaces don't change: the CLI still draws a custom renderer only with
`--trust`, on every revision, because there the person running the CLI is the
one granting.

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
  every rebuild changes the digest, and with builds from source a new CLI
  release changes it too.

### The comment's images

Compare draws each changed projection light and dark in a headless browser with
the browser's own sandbox on. With this design it draws with the renderer the
table above picks, composed with the base artifact's runtime. The compare job
holds no write token, and only its first step gets a token at all
([pull request comments](../setup/pull-request-comments.md)), so a renderer
running there reaches no credential; it does run on a runner with network
access, the same exposure as the producer's own snapshots with `trust: true`
today.

### The Artifacts tab page

`--pr-artifact` embeds the renderer's build and runtime, composed into the
`srcdoc` frame it already uses for built-ins. The page's constraints apply to
the renderer:

- **No WebAssembly, Workers or `blob:` frames.** Kit renderers work there
  already: the kit's graph layout runs in the document when it can't start a
  Worker (`packages/renderers/kit/src/engine/browser.ts`). A renderer that uses
  WebAssembly or Workers of its own fails to draw there; the page falls back to
  its still and change list, as it does when scripts don't run. The renderer
  checks gain a constrained profile (no Worker, no WebAssembly, `srcdoc`) so
  `check` says so before CI does.
- **16 MiB.** The runtime and build are gzipped and base64'd as the page's other
  parts are, about a few hundred KB together for a kit renderer. If the page
  would exceed the limit with them, compare writes it with the built-in renderer
  and says why, rather than skipping the projection.
- **Notices.** The page's notices gain the build's own, as `--html` does for a
  custom renderer today (`packages/cli/src/html_export.rs`, `notices`).

The page is published by the artifact command from what compare wrote, so the
security rules on that page don't change: compare runs in `workflow_run`, never
in the pull request's run.

### Fork pull requests

The base push run is never a fork's, so a fork's pull request is drawn by the
base's renderer exactly as a same-repository one is, with nothing from the fork
running anywhere but its own `pull_request` run. This gives back what
[renderer trust](renderer-trust.md#what-we-gave-up) gave up for forks, without
`trust: true` on the fork's run.

## Hosted views

Hosted views are separate services built on the published artifact contract;
none is part of this repository
([Layer 6](../guides/security.md#layer-6-nothing-from-your-repository-runs-in-a-hosted-view)).
This is what any of them needs to draw a repository's renderer.

### What the reader trusts

When a repository's renderer runs in a reader's browser, the reader relies on:

- **The repository's maintainers,** who merged that renderer and granted trust
  to its commit's code. What it could misuse is the repository's own data, which
  the reader can already read, and which those maintainers could leak in many
  other ways.
- **The frame sandbox,** for everything that isn't the repository's: the
  reader's session, cookies and storage, the host page, other origins and their
  machine. The renderer gets an opaque origin, no network, no forms, no
  top-level navigation.

What it can't rely on the sandbox for is the renderer's honesty: a renderer can
draw a change smaller than it is
([renderer trust, misleading renderers](renderer-trust.md#what-a-renderer-can-do)).
A pull request can't exploit that, because only the base's renderer draws.

So the recommendation is no per-reader opt-in, but a visible label, always:
which renderer drew ("Drawn by this repository's renderer, Service map, as
merged at `abc1234`") and a one-click switch to the built-in view, which hosts
already keep available ([domain model](../models/domain-model.md)). A per-reader
opt-in is the alternative if the owner prefers it (see
[Open decisions](#open-decisions)).

### What a hosted view must do

- Draw only a renderer from a **verified base push artifact**: the base branch's
  push run in the same repository, never a fork's, whose manifest passes every
  existing check and records `trust: true`.
- Verify each renderer file's size and SHA-256 against its entry, and compose it
  only with the runtime its entry names, from the same artifact.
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

Three ways out of a renderer frame aren't covered by tests today: navigating
itself, WebRTC, and DNS prefetching.

**The design doesn't depend on closing them.** Every renderer it draws was
merged and granted trust by the repository's maintainers, and the data it could
leak through them is that repository's. That is the same bargain as running a
trusted extractor in CI. Closing them would matter for drawing code nobody
granted, such as a pull request's renderer, which this design rules out.

They're still worth hardening, as defence in depth, before hosted views draw
custom renderers:

- **Self-navigation.** A frame's navigation is checked against its embedder's
  `frame-src`. Hosts that embed renderers should admit no remote origin there,
  and a browser test should show a renderer's `location` change to a remote URL
  being blocked in Chromium and WebKit, in the viewer, the `--html` page and a
  hosted view's frame.
- **WebRTC.** No content security policy directive browsers ship blocks it. A
  test should record what a sandboxed, opaque-origin frame can open, so a change
  in browsers is noticed.
- **DNS prefetch.** A test should show whether a renderer can trigger a lookup
  with `<link rel="dns-prefetch">` or `preconnect` under `RENDERER_CSP`, and the
  renderer response headers should turn prefetching off where browsers honour
  it.

## Migration and `check`

Dropping committed `dist/` is a breaking change, which is acceptable before 1.0.

- `projections init --renderer custom` scaffolds a `source` renderer: a
  `renderer.json` with `view`, no `dist/` and a `.gitignore` entry for it.
- `projections migrate` converts a `{bundle: "<dir>/dist"}` definition whose
  package uses `rendererConfig` into `{source: "<dir>"}`, filling
  `renderer.json` from the committed `dist/renderer.json` and the `view` or
  `entry` from `vite.config.ts` when it's a string literal (otherwise it asks).
  It doesn't delete `dist/`; it says to.
- `check` builds every `source` renderer, with or without `--trust`, and reports
  build errors with file and line. Its stale-bundle rule applies only to a
  `bundle` inside the repository with `sources`, and suggests migrating. The
  browser renderer checks still need `--trust`, and gain the constrained profile
  above.
- `doctor` reports source renderers, their last build and third-party packages
  that aren't installed.
- The VS Code extension and viewer rebuild a `source` renderer in-process on
  save instead of running `watch`; `renderer_builds` keeps serving `bundle`
  renderers.
- Docs to update: [first projection](../setup/first-projection.md),
  [create a projection](../agents/create-projection.md),
  [develop a renderer](../guides/develop-a-renderer.md),
  [definitions](../contracts/definitions.md),
  [renderer frames](../contracts/renderer-frames.md),
  [CI artifacts](../contracts/saved-documents.md#ci-artifacts),
  [pull request comments](../setup/pull-request-comments.md), the pull request
  artifacts page, [security](../guides/security.md) Layers 4 to 6,
  [how it works](../guides/how-it-works.md#trust), the
  [trust contract](../contracts.md#trust) and the skill
  (`packages/cli/templates/SKILL.md`).

This repository's `built-ins` self-projection can then use its own table
renderer from source instead of the built-in `api` renderer (#996).

## Phasing

1. **Spike the bundler** (days): Rolldown, then Oxc if needed, against the bar
   in [The bundler](#the-bundler). Settle the limits.
2. **Source renderers locally** (#996, the smallest useful slice):
   `renderer.json` as data, `{source}`, the embedded bundler, the runtime in the
   CLI, the cache, `check`, `init`, `migrate`, the VS Code rebuild, docs. Trust
   rules unchanged. Everyone who views a repository stops needing its build
   output.
3. **Renderers in CI artifacts:** artifact version 3, the producer's builds,
   compare drawing the base's renderer for the comment's images, `--html` and
   `--pr-artifact`, the `custom-renderers` switch, the constrained check
   profile, and the trust contract's new wording for consumers.
4. **Hosted views:** the requirements above, the sandbox-gap tests, and the
   contract's Layer 6 rewrite.
5. **Later:** built-in renderers on the shared runtime (the CLI embeds about a
   dozen bundles that each carry their own React and kit), a React-free runtime,
   and a versioned runtime API at 1.0.

Phases 3 and 4 depend on phase 2 only for the build; a `bundle` renderer could
travel in artifacts first if that ordering helps.

## Open decisions

For the project's owner:

1. **Is building trust-free?** Recommended: yes, for `source` renderers built by
   the embedded bundler, with drawing still trust-gated. The alternative is to
   gate the build behind `--trust` too, as #996 first proposed, which costs
   `check`'s build errors without trust and a producer's builds without
   `trust: true`, and buys nothing a reader can see.
2. **Whose grant lets a consumer draw?** Recommended: the base push run's
   `trust: true`. Alternatives: a renderer-only producer input, or no grant.
3. **Consumer default.** Recommended: the pull request workflow draws custom
   renderers by default when the grant exists (`custom-renderers: true`).
   Alternative: off until a workflow opts in.
4. **Readers.** Recommended: no per-reader opt-in, an always-visible label and
   built-in switch. Alternative: a per-reader opt-in in hosted views.
5. **The bundler.** Recommended: Rolldown if the spike passes, else Oxc and
   Lightning CSS.
6. **Runtime versions.** Recommended: exact runtime identity, carried in every
   artifact, until 1.0.
7. **`{bundle}`'s future.** Recommended: keep it for distributed and
   custom-built renderers. Alternative: remove it from definitions and accept
   only packages and saved documents.
