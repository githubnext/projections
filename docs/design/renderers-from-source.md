# Renderers from source, in artifacts and hosted views

Status: **design; the main questions are decided** (see [Decided](#decided)).
Nothing here is built. It covers three problems together because they share one
answer:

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

## The design in brief

- **Build from source, in the CLI.** A definition names a renderer's source
  directory (`"renderer": {"source": "renderer"}`) and the CLI builds it on
  demand with an embedded bundler, cached by the digest of what the build read.
  Nobody commits `dist/`.
- **Building is not running.** The embedded bundler reads files and runs none of
  the repository's code: no `vite.config.ts`, no plugins, no PostCSS config, no
  install scripts. Third-party packages are read from an installed
  `node_modules` that matches the renderer's lockfile; Projections never
  downloads them. So a build needs no trust, like a built-in extractor that only
  reads files. Running the built renderer is still repository code and still
  needs trust, on every surface, as today.
- **Any framework, or none.** Nothing assumes React. A renderer declares its
  build as framework-neutral data (entry, JSX settings, styles) and builds from
  source whether it uses the kit's React half, the framework-free kit, Lit,
  Preact, Vue's render functions or plain DOM code. A framework that needs its
  own compiler (Svelte, Vue's single-file components) keeps building with its
  own toolchain, as a `bundle`.
- **An optional, layered runtime.** The CLI can supply a shared runtime so a
  renderer's build holds only its own code: `sdk` (the framework-free renderer
  SDK and kit) or `react` (React and the kit's React half, on top of `sdk`). A
  renderer may also declare `none` and bundle everything it imports. A React kit
  renderer's build shrinks from the ~600 KB every bundle carries today to
  kilobytes; another framework's build carries that framework. The frame's
  content security policy admits no origin, so the host still puts the runtime
  inside each frame's document; what shrinks is what's stored, cached and
  shipped. A build names each runtime it was linked against by digest, so there
  is no compatibility promise to keep between versions.
- **CI ships renderers the way it ships comparators.** The producer builds the
  renderers of the commit it projected and puts them in its artifact (a new
  version, 3), content-addressed, beside one copy of each runtime they use. For
  a pull request, the **base branch's push run** supplies the renderer, as it
  supplies the comparator: only code already merged ever draws, and a pull
  request can't change how its own changes are drawn.
- **The grant is the repository's, recorded.** A consumer draws the base run's
  renderer only when that run had `trust: true`, which its manifest already
  records. That is the maintainers' trust grant for that commit's code, made in
  the workflow on the base branch and verified from GitHub, not inferred from
  local Git state. Any surface can still switch to the built-in renderer, and
  every surface labels which renderer drew.
- **Custom renderers draw by default.** Most useful renderers will be custom, so
  drawing one is the norm, not an opt-in: wherever the grant exists, every
  surface draws the repository's renderer without being asked, and offers a
  switch back to the built-in one.
- **Hosted views follow the same rule.** A hosted view may draw a repository's
  renderer from a verified base push artifact under the conditions in
  [Hosted views](#hosted-views). Nothing from a pull request ever runs in one.

The smallest useful slice is building from source locally (#996 alone); CI
artifacts and hosted views follow. See [Phasing](#phasing), [Decided](#decided)
for what the project's owner has settled, and [Still open](#still-open).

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
the page holds the engine as JavaScript and loads renderer frames as `srcdoc`
(`packages/cli/src/html_export/pr_artifact.rs`; CHANGELOG 0.8.0). Custom
renderers are left out.

## Goals and non-goals

Goals:

- A repository draws its projections with its own renderer straight from source,
  with no committed build output, and with no install at all for a renderer that
  imports only what its runtime supplies.
- Any web framework, or none. The kit's React half is the default way to write a
  renderer, never a requirement.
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
`accepts`, `nouns`), plus the declarations `rendererConfig` takes today only as
code. They're framework-neutral, and none defaults to React:

| Field          | Meaning                                                                                                                                                                                                                                                                                                                       |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `entry`        | The module that starts the renderer: it connects to the host itself (`connectRenderer` from `/renderer`) or through the kit (`mountRenderer`). Any framework, or none                                                                                                                                                         |
| `view`         | Sugar for the kit's React shell, as `rendererConfig({view})` is today: a module exporting `View`, which the build mounts with `mountRenderer`. Only with `runtime: "react"`. Give exactly one of `entry` and `view`                                                                                                           |
| `runtime`      | Which [shared runtime](#the-shared-runtime) the host supplies: `"react"`, `"sdk"` or `"none"`. Required, so nothing is assumed                                                                                                                                                                                                |
| `jsx`          | How to compile JSX: `{"importSource": "<package>"}` for the automatic runtime of that package (`react`, `preact`, `vue`, …), or `{"factory": "h", "fragment": "Fragment"}` for the classic one. Absent, the build reads `jsx` and `jsxImportSource` from `tsconfig.json`; with neither, a `.jsx` or `.tsx` module is an error |
| `styles`       | Stylesheets to include besides those modules import. Plain CSS only                                                                                                                                                                                                                                                           |
| `capabilities` | What `rendererConfig`'s `capabilities` and `changeHighlighting` declare today, for a `view`'s generated entry; an `entry` declares its own when it connects                                                                                                                                                                   |

The source file has its own schema, `renderer-source/v0.json`: the manifest's
fields plus these, with `runtime` required. The built manifest's schema,
`renderer/v0.json`, and the hosts' strict parser don't change, because the build
writes the manifest without the build fields. `rendererConfig()` reads the
source too, so `npm run dev`, the workbench and `npm test` build exactly what
the CLI builds. This landed first, in
[#1302](https://github.com/githubnext/projections/pull/1302).

Three renderers: React, no framework, and Preact. The scaffold's, on the kit's
React half:

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "service-map",
  "title": "Service map",
  "runtime": "react",
  "view": "src/view.tsx",
  "jsx": {"importSource": "react"},
  "comparisonModes": ["diff", "side-by-side", "animated", "swipe"],
  "capabilities": {"drawsRelationships": true}
}
```

The [minimal template](../../examples/renderers/minimal), plain DOM code on the
SDK with no framework at all. Its `src/main.ts` imports `./styles.css`,
`connectRenderer` and `applyEnvironment` from
`@githubnext/projections-sdk/renderer` and the document types from `/schemas`,
and builds its outline with `document.createElement`; it needs nothing else:

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "minimal",
  "title": "Minimal outline",
  "handles": [],
  "runtime": "sdk",
  "entry": "src/main.ts"
}
```

And a renderer on Preact, a framework the CLI doesn't supply. It lists `preact`
in its `package.json` dependencies and pins it in its `package-lock.json`; the
build bundles Preact (about ten KB) into the renderer's own output:

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "release-train",
  "title": "Release train",
  "runtime": "sdk",
  "entry": "src/main.tsx",
  "jsx": {"importSource": "preact"},
  "styles": ["src/train.css"]
}
```

Lit (tagged templates, no JSX), Vue with render functions or `h`, and Solid or
Mithril with hyperscript build the same way. A framework whose source format
needs its own compiler doesn't: Svelte components, Vue single-file components,
Angular templates and Solid's JSX transform are compiled by the framework's own
JavaScript, which the embedded bundler would have to run (see the next section).
Those renderers keep `{bundle}`, built by their own toolchain. Running such
compilers in a sandbox, as comparators run, is possible later but not proposed
here.

`{bundle}` also stays (decided) for a renderer someone else built (see
[Distributed renderers](#distributed-renderers)) and as the escape hatch for a
renderer that needs any other build step (Tailwind, a Vite plugin). It keeps
today's rules exactly: a bundle is already one self-contained document, which
every host serves as it does today, and in artifacts it's a `prebuilt` entry
verified like any other file.

Supporting it is worth it unless it gets messy. Messy would look like any of
these, and any one is the signal to revisit:

- The CLI service keeps two build paths alive for long: `renderer_builds`
  running npm `watch` scripts with its own lifecycle, tasks and problem matcher
  for bundles, beside in-process builds for sources, and the two keep diverging
  in bugs or features (a capability one has that the other must copy).
- A surface needs a second way to draw: a host that can't serve a bundle the way
  it serves a composed document, so every host carries two frame paths.
- Artifacts or hosted views need rules for prebuilt documents that builds don't
  need: separate limits that keep growing, or checks that can't be made on a
  document nobody built from source.
- Checks or migration need bundle-only special cases that the conformance suite
  can't cover with one renderer.

Then the fallback is to drop `{bundle}` from definitions and keep built output
only where it's distributed: `projections renderer build --out` for published
packages, and the documents that embed a build.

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
- third-party packages the renderer's lockfile pins, from an installed
  `node_modules` whose versions and integrity match it
  ([below](#third-party-packages-and-workspaces)).

It transforms them (type stripping, JSX, CSS bundling, minification) with
Projections' own code, and never evaluates them. It doesn't read
`vite.config.*`, PostCSS, Tailwind or Babel configuration, doesn't load plugins,
doesn't run a framework's compiler, and never installs or runs install scripts.
A feature that needs any of those is a reason to keep `{bundle}`. The output is
code, but code that only ever runs in a renderer frame, under the same trust
rule as any renderer.

So a build is like a built-in extractor that only reads files, and needs no
trust (decided):

| Step                                             | Runs                                                  | Needs trust                                                                       |
| ------------------------------------------------ | ----------------------------------------------------- | --------------------------------------------------------------------------------- |
| Build a `source` renderer (embedded bundler)     | Projections' code, reading files                      | Never                                                                             |
| Build a `bundle` renderer (`npm run build`)      | Repository code (npm scripts, Vite)                   | Always, as `renderer_builds` today                                                |
| Read a renderer's installed third-party packages | Projections' code, checking them against the lockfile | Never                                                                             |
| Install packages with `npm ci`                   | Install scripts                                       | The person or CI job, as for the application; the CLI never installs or downloads |
| Draw any custom renderer (`source` or `bundle`)  | Repository code in a sandboxed frame                  | Always (see [The grant](#the-grant))                                              |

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
  Third-party packages are the one exception, read only from an installed
  `node_modules` that matches what the lockfile pins.
- **Bounded.** A file count, a total input size, an output size and a time limit
  (constants, with the numbers settled in the spike), each failing the build
  with what exceeded which limit.
- **Deterministic.** The same inputs and CLI give the same bytes, so a digest
  identifies a build and two producers agree.

### The bundler

The CLI is one native executable and must keep building and running without Node
for this, so the bundler is a library it links:

| Option                                                                                                                                | For                                                                                                                                                      | Against                                                                                                                                                                                                                                                                                                                                              |
| ------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Rolldown](https://rolldown.rs) as Rust crates                                                                                        | Vite's own bundler, so output and resolution semantics match what authors run with `npm run dev`; handles `node_modules`, CommonJS interop, tree shaking | Its crates are published but [carry no semver, documentation or support](https://rolldown.rs/apis/rust-crates); pinned exactly, every update is ours to vet. 1.5.1's Oxc crates need rustc 1.98, newer than this repository's pinned 1.97.1, so adopting it means a toolchain bump or an older release. Binary size to measure. CSS support is young |
| [Oxc](https://oxc.rs) (resolver, transformer, minifier) and [Lightning CSS](https://lightningcss.dev), with a small linker of our own | Stable, widely embedded crates; we own a small, auditable linker                                                                                         | The linker (module registry, CommonJS interop, no tree shaking at first) is ours to build and test; third-party packages bundle larger                                                                                                                                                                                                               |
| esbuild as a sidecar binary                                                                                                           | Mature                                                                                                                                                   | A second executable per platform to ship, sign and update                                                                                                                                                                                                                                                                                            |
| Vite through Node                                                                                                                     | Identical to today                                                                                                                                       | Needs Node and an installed SDK: the `npm install` this removes                                                                                                                                                                                                                                                                                      |

**Decided:** start with Rolldown. Oxc and Lightning CSS are the documented
fallback if it fails the bar. The bar: every built-in renderer and the
[conformance renderers](#conformance) built as `source` renderers pass the
renderer harness unchanged; the CLI grows by less than an agreed size; a small
renderer builds in well under a second cold.

#### Bundler spike: Rolldown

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
  kept stylesheets out of the JavaScript graph; the CLI collects the stylesheets
  the graph imports and bundles them with
  [Lightning CSS](https://lightningcss.dev), as the fallback row of the table
  above already planned.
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

#### Rolldown or Oxc and Lightning CSS, side by side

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

### Third-party packages and workspaces

Imports the declared runtime supplies resolve to it, and need nothing installed.
Every other bare import is a third-party package bundled into the renderer's
build, with its license in the build's notices, as `rendererBundlePlugin` does
today (`bundleNotices`): a framework (Preact, Lit, Vue), a chart or layout
library, or, under `runtime: "none"`, the SDK itself.

Projections doesn't download them (decided; see [Decided](#decided), the
downloads rule). Putting dependencies on a machine is the person's or the CI
job's job, as it is for the application:

- **Installed and matching the lockfile.** The renderer's package, or the npm
  workspace it belongs to, has a `package-lock.json` (other lockfiles can
  follow). Every bare import must resolve to a package the lockfile pins, and
  the copy under `node_modules` must have the version and `integrity` the
  lockfile records, as npm writes both into `node_modules/.package-lock.json`.
  That check is about metadata only: it says the installed package is the one
  the lockfile pins, not that its files are still the bytes npm unpacked
  (`integrity` hashes the tarball, which isn't kept, and editing an installed
  file changes neither record). The bytes count another way: every installed
  file the build bundles is an input, hashed into the build's identity like a
  repository file (see [The cache](#the-cache)), so a changed file makes a
  different build, never a cache hit on the old one. Verifying installed bytes
  against the registry would need the tarball, which is a download, so the
  design doesn't: what's installed is the person's or the CI job's
  responsibility, as for the application itself. The CLI reads those files and
  nothing else; it never installs, never runs lifecycle scripts and never writes
  `node_modules`.
- **Only what's imported.** It checks what the entry's import graph reaches, not
  the whole lockfile, so a missing development dependency (Vite, Playwright,
  type packages) never stops a build.
- **Missing or mismatched fails clearly.** An import the lockfile doesn't pin, a
  package that isn't installed, or one whose version or integrity differs from
  the lockfile's fails the build with what to do, for example: "The service-map
  renderer imports `preact`, which isn't installed. Install the renderer's
  dependencies (`npm ci` in `.github/projections/service-map/renderer`) to draw
  this revision with its custom renderer." The host draws with the built-in
  renderer meanwhile, as for any [failed build](#when-a-build-fails).

So a renderer that imports only what its runtime supplies (every kit renderer
without other packages) draws with no install anywhere. One with third-party
packages draws wherever they're installed: a developer's checkout after
`npm ci`, and a CI job, which by design runs Projections last, after its
installs, build and tests ([AGENTS.md](../../AGENTS.md#invariants)).

The case this leaves out is a past revision whose dependencies differ from
what's installed: comparing with an older commit locally, say, when the renderer
has since added or upgraded a package. That revision's build fails with the
message above and draws with the built-in renderer. For pull requests it rarely
matters: the comment, the Artifacts tab and hosted views draw the build the
base's own CI job made, with its own install
([Renderers in CI artifacts](#renderers-in-ci-artifacts)), which is the path
that matters. Revisit downloading only if real users hit "past revision, not
installed".

What that does to size, per renderer:

| Renderer                          | Its build carries                              | The host adds                                                 |
| --------------------------------- | ---------------------------------------------- | ------------------------------------------------------------- |
| On the kit's React half (`react`) | Its own code: kilobytes                        | The `react` and `sdk` runtimes, together about today's bundle |
| Plain DOM on the SDK (`sdk`)      | Its own code                                   | The `sdk` runtime, which has no React                         |
| Another framework (`sdk`)         | Its own code and the framework (Preact ~10 KB) | The `sdk` runtime                                             |
| Self-contained (`none`)           | Everything it imports, the SDK included        | Nothing                                                       |

The sizes are estimates until the spike measures them. Frameworks bundled into
builds aren't shared: two Preact renderers carry Preact twice, which is small
beside what they no longer commit. A shared layer for third-party frameworks is
not proposed.

A repository that shares code between renderers keeps them in an npm workspace
([sharing code across renderers](../guides/develop-a-renderer.md#sharing-code-across-renderers)).
The bundler reads the root `package.json`'s `workspaces` to resolve a sibling
workspace package from source, so in-repository sharing needs nothing installed.

### The cache

The cache key is the digest of the build's inputs: every file the build read
(its path and bytes, installed third-party files included), every import's
resolution (see below), the renderer's `renderer.json` (its `runtime` included),
and the CLI's version (which fixes the bundler and the runtimes).

A build records its inputs beside its output, so a later lookup can reuse it
without transforming or bundling anything. Checking the files it read isn't
enough, because the set of files can change which file an import picks: after
`./helper` resolved to `src/helper/index.js`, adding `src/helper.js` changes
nothing the build read, yet a fresh build would bundle the new file. So the
record also holds each import's resolution, and a lookup first resolves every
recorded import again, with the same resolver and its full candidate order
(extensions, `index` files, `package.json` `exports`, `tsconfig.json` `paths`),
which reads directory listings and manifests but transforms no code. The entry
is reused only if every import resolves to the same file and every file has the
same bytes: for a commit, compared as Git blob IDs without reading the files;
for the working tree and installed packages, by hashing them, as
`renderer_builds` already scans sources
(`packages/cli/src/renderer_builds/sources.rs`). Any difference is a miss and a
fresh build, never a stale renderer.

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

The runtime is optional, and comes in layers. Each is built once per release
into one script that exposes its public entry points to renderer code:

| Runtime | Supplies                                                                                                                               | For                                                                      |
| ------- | -------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| `sdk`   | The framework-free renderer SDK and kit: `@githubnext/projections-sdk/renderer`, `/kit` and `/kit/base.css` (`/schemas` is types only) | Plain DOM renderers, and renderers on a framework they bundle themselves |
| `react` | `sdk`, plus `react`, `react-dom`, `/kit/react`, `/renderer/react` and `/kit/react.css`                                                 | Renderers on the kit's React half, the scaffold's default                |
| `none`  | Nothing                                                                                                                                | A renderer that bundles everything it imports, as a bundle does today    |

`react` is a layer on `sdk`: a frame that uses it gets both scripts, and a page
that draws both kinds holds `sdk` once. A renderer's build treats the imports
its runtime supplies as external and refers to the runtime for them; it bundles
everything else.

A renderer frame's policy grants no source, so a frame can't fetch a runtime
from anywhere. The host composes each frame's document from the runtimes and the
renderer's build: a `<style>` and a `<script>` for each. A React kit renderer's
document is about the size of today's bundle; an `sdk` renderer's is smaller.
What shrinks is everything stored and shipped: no committed output, a KB-sized
cache entry, an artifact that carries each runtime once whatever the number of
renderers, and pages like `--html` that hold several renderers but each runtime
once.

### Versions

Each runtime is identified exactly, by the digest of its script. A renderer's
build names the runtimes it was linked against by digest (and, for people, the
SDK version), or none for `runtime: "none"`. A host composes a build only with
exactly those runtimes:

- The CLI builds with its own runtimes and serves its own builds, so locally
  they always match.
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
the copies from artifacts. Before 1.0 the kit's API changes between most
releases, so such a version would change nearly every release or promise
compatibility we don't test. Revisit it at 1.0, when a hosted view could keep
the runtimes of supported versions and artifacts could leave them out.

### How each surface supplies it

| Surface                                                             | Where the runtimes come from               | How the frame gets its document                                                              |
| ------------------------------------------------------------------- | ------------------------------------------ | -------------------------------------------------------------------------------------------- |
| The viewer, Inspector and VS Code (the CLI service)                 | The CLI's own                              | Composed by the service and served at `/custom-renderers/…` with `RENDERER_CSP`, as today    |
| `--png`, `--apng`, the `screenshot` tool, `check`                   | The CLI's own                              | The same composed document                                                                   |
| `--html`                                                            | Embedded in the page, once                 | Composed in the page into the `blob:` documents it already uses                              |
| `--pr-artifact`                                                     | Embedded in the page, once                 | Composed in the page into `srcdoc` frames, as built-ins are                                  |
| Saved documents with `--projections DIR`, Pages, published packages | Inside a self-contained bundle (see below) | As a `bundle` today                                                                          |
| CI consumers (compare)                                              | The base push run's artifact               | Composed by the CLI that compares, from the runtimes the artifact carries                    |
| Hosted views                                                        | The base push run's artifact               | Composed in the browser, in a frame under `RENDERER_CSP` (see [Hosted views](#hosted-views)) |

### Distributed renderers

Built output stays right for anything viewed without the CLI that built it. A
new `projections renderer build <id> --out DIR` writes a self-contained `bundle`
(its runtimes and build in one `index.html`, plus `renderer.json` and notices),
exactly the shape `{bundle}` reads. A published renderer package ships that.
`--html`, `--pr-artifact`, Pages and saved documents embed a build and its
runtimes when they're written. `{bundle}` and these outputs are how a renderer
travels; `{source}` is how a repository draws itself.

### Types and authoring

The CLI's runtime is what draws, but an editor and `tsc` still need the SDK's
types, and the workbench and `npm test` still use the SDK's Vite integration. So
an author keeps `@githubnext/projections-sdk` as a development dependency (a
dependency under `runtime: "none"`, which bundles it), and `check` and `doctor`
keep warning when its version differs from the CLI's. What goes away is the
install for everyone else: teammates, reviewers, CI producers and every consumer
draw without it.

## Renderers in CI artifacts

### The producer builds its own commit's renderers

The root Action already projects the commit its job checked out. It also builds
every custom renderer the projected definitions name, with the CLI's embedded
bundler, and puts them in the artifact. This keeps the invariant: a producer
processes only its own commit, and only by reading it
([AGENTS.md](../../AGENTS.md#invariants)).

The build needs no trust, so it happens whether or not the run has
`trust: true`; whether anything draws it is decided by consumers. This is the
path that matters for everything a reviewer sees: comments, the Artifacts tab
and hosted views draw the build the producer made, never one a consumer makes.
The producer's job runs Projections last, after its installs, build and tests,
so a renderer's third-party packages are already installed there and the build
reads them as any local build does. If the job didn't install them, the
renderer's entry records the failure with the same message as locally, and
consumers draw with the built-in renderer.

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
      "notices": {"sha256": "<hex>", "bytes": 912},
      "runtime": ["<sdk hex>", "<react hex>"],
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
- `runtime` lists the digests of the runtimes the build was linked against, in
  the order a frame loads them; it's empty for a `runtime: "none"` build. The
  artifact carries only the runtimes its builds name, each once. A framework a
  renderer bundles is inside its build, not a runtime.
- `manifest` is the built `renderer.json`, so a consumer can check `accepts` and
  comparison modes without loading code.
- Limits join the `writer` profile (decided; see [Limits](#limits-decided)): a
  build up to 4 MiB, a runtime up to 2 MiB and a prebuilt document up to 8 MiB,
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
  every rebuild changes the digest, and with builds from source a new CLI
  release changes it too.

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
- **16 MiB.** The runtimes and build are gzipped and base64'd as the page's
  other parts are. The [size spike](#size-spike-pull-request-artifact-pages)
  below put real custom bundles into real pages: with one, a page is 8.0 to 9.8
  MB, about half the limit, because it carries every built-in renderer too. The
  encoded page's size is what decides: if a page would exceed the limit with the
  renderer, compare writes it with the built-in renderer, rather than skipping
  the projection, and the page says so in its info banner, since the reader is
  looking at a degraded result. The banner names the renderer and gives its size
  against the limit, and says what to do, for example: "Drawn with the built-in
  graph renderer: with the custom renderer Service map (5.2 MiB), this page
  would be 17.1 MiB, over GitHub's 16 MiB limit for an artifact. Keep the
  renderer's build under 4 MiB, or view this comparison locally with
  `projections compare --trust`." The comment's images say the same in one line.
  Nothing else about the renderer goes in the banner: a page drawn with the
  custom renderer as expected shows only its usual label.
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

Decided on 2026-12-17 from the spike above. The per-file limits bound what a
build, runtime or bundle may hold; they're guards, not a promise that a page
fits. What decides whether a page carries the custom renderer is its encoded
size against GitHub's limit, measured when compare writes it.

| What                                                | Limit                                 | Why                                                                                                                                                               |
| --------------------------------------------------- | ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A source renderer's build (its module and CSS, raw) | 4 MiB                                 | 5 times the largest real custom bundle and 1.5 times the largest built-in renderer                                                                                |
| Each shared runtime (raw)                           | 2 MiB                                 | A whole SDK-only renderer is 0.27 MB and a React kit renderer 0.84 MB, runtime included. It's Projections' own code, so the limit guards against a broken release |
| A prebuilt, self-contained bundle (`{bundle}`, raw) | 8 MiB                                 | Room for a bundle with its own framework and assets; at the sampled ratios about 4 MB packed, though only the page check is authoritative                         |
| A pull request artifact page                        | GitHub's 16 MiB, unchanged            | Compare measures the encoded page with the custom renderer; over the limit, it draws with the built-in renderer and says so in the banner                         |
| An artifact (`writer` profile)                      | The existing `files` and `totalBytes` | Each distinct build, runtime and prebuilt document counts once                                                                                                    |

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

- `projections init --renderer custom` scaffolds a `source` renderer on the
  kit's React half: a `renderer.json` with `runtime: "react"` and `view`, no
  `dist/` and a `.gitignore` entry for it. A plain DOM renderer starts, as
  today, from a copy of `examples/renderers/minimal`, now with `runtime: "sdk"`
  and `entry`.
- `projections migrate` converts a `{bundle: "<dir>/dist"}` definition whose
  package uses `rendererConfig` into `{source: "<dir>"}`, filling
  `renderer.json` from the committed `dist/renderer.json`, the `view` or `entry`
  from `vite.config.ts` when it's a string literal (otherwise it asks), `jsx`
  from `tsconfig.json`, and `runtime` from what the package imports: `react`
  when it imports React or the kit's React half, `sdk` when it imports only the
  framework-free SDK, `none` if it asks for a self-contained build. It doesn't
  delete `dist/`; it says to.
- `check` builds every `source` renderer, with or without `--trust`, and reports
  build errors with file and line. Its stale-bundle rule applies only to a
  `bundle` inside the repository with `sources`, and suggests migrating. The
  browser renderer checks still need `--trust`, and gain the constrained profile
  above.
- `doctor` reports source renderers, their runtime, their last build, and
  third-party packages the lockfile doesn't pin, that aren't installed, or whose
  installed version or integrity differs from the lockfile's.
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
  [trust contract](../contracts.md#trust) (security Layer 1 already states the
  downloads rule) and the skill (`packages/cli/templates/SKILL.md`).

This repository's `built-ins` self-projection can then use its own table
renderer from source instead of the built-in `api` renderer (#996).

### Conformance

"Any framework, or none" holds only if something checks it. This repository's CI
builds these renderers from source with the CLI, with nothing installed but what
each renderer's own lockfile pins, and runs each through the renderer harness,
including the constrained Artifacts tab profile:

- the React scaffold from `projections init --renderer custom` (`react`);
- [`examples/renderers/minimal`](../../examples/renderers/minimal), plain DOM
  code on the SDK (`sdk`);
- a small renderer on a framework the CLI doesn't supply, with JSX from
  `jsx.importSource` (Preact), installed from its committed lockfile (`sdk`),
  plus the same renderer without its install, which must fail with the
  actionable message and draw with the built-in renderer;
- the same minimal renderer built self-contained (`none`).

Each must build without `--trust`, draw with it, and pass the checks every
built-in passes. The harness also checks that an `sdk` or `none` frame loads no
React, as the SDK's pack check confirms for Vite builds today
(`packages/sdk/scripts/check-pack.mjs`).

## Phasing

1. **Spike the bundler** (days): Rolldown, then Oxc if needed, against the bar
   in [The bundler](#the-bundler). Settle the limits.
2. **Source renderers locally** (#996, the smallest useful slice):
   `renderer.json` as data, `{source}`, the embedded bundler, the `sdk` and
   `react` runtimes in the CLI (and `none`), installed packages checked against
   the lockfile, the cache, `check`, `init`, `migrate`, the VS Code rebuild, the
   [conformance renderers](#conformance), docs. Trust rules unchanged. Everyone
   who views a repository stops needing its build output.
3. **Renderers in CI artifacts:** artifact version 3, the producer's builds,
   compare drawing the base's renderer for the comment's images, `--html` and
   `--pr-artifact`, the `custom-renderers` switch, the constrained check
   profile, and the trust contract's new wording for consumers. The same pull
   request updates the pull request artifacts page,
   `docs/setup/pull-request-artifacts.md`
   ([#1242](https://github.com/githubnext/projections/pull/1242)), which says
   every page draws with the built-in renderer because custom renderer code
   isn't published in an artifact: its "Custom renderers" bullet under "What's
   left out" and the matching sentence in "What a reader sees" (drawn with the
   same built-in renderer as the comment's images) change to say the page draws
   with the base's renderer when the base run granted trust, and with the
   built-in one otherwise, with the label and switch.
4. **Hosted views:** the requirements above, the sandbox-gap tests, and the
   contract's Layer 6 rewrite.
5. **Later:** built-in renderers on the shared runtime (the CLI embeds about a
   dozen bundles that each carry their own React and kit), running framework
   compilers (Svelte, Vue single-file components) in a sandbox, and a versioned
   runtime API at 1.0.

Phases 3 and 4 depend on phase 2 only for the build; a `bundle` renderer could
travel in artifacts first if that ordering helps.

## Decided

The project's owner settled these on 2026-12-16, except where marked.

1. **Building is trust-free.** A `source` renderer built by the embedded bundler
   runs no repository code, so building needs no trust. Drawing still does, on
   every surface.
2. **The base push run's `trust: true` is the grant** that lets a renderer draw
   in CI and on any consumer of its artifact.
3. **Custom renderers draw by default, everywhere.** Custom renderers are the
   norm, not an opt-in. The pull request workflow defaults
   `custom-renderers: true`, and every surface draws the repository's renderer
   whenever the grant exists, with a switch back to the built-in one.
4. **No per-reader opt-in.** Every view labels which renderer drew it and offers
   the built-in switch.
5. **Rolldown** is the bundler to start with. Oxc and Lightning CSS stay the
   documented fallback if Rolldown fails the spike's bar.
6. **Exact runtimes, no compatibility promise until 1.0** (a coordinator
   decision; the owner had no strong preference). Runtimes are optional and
   declared per renderer (`react`, `sdk` or `none`). A build names the exact
   digest of each runtime it was built against, `none` naming nothing, and every
   artifact or document that carries a build carries those runtimes. Nothing
   promises a build works with another runtime before 1.0.
7. **Committed bundles stay supported,** for published and custom-built
   renderers, unless supporting them gets messy;
   [A source renderer](#a-source-renderer) lists what messy would look like.

8. **Projections doesn't download things onto a user's machine** (a standing
   rule, 2026-12-17). Users and their CI jobs install what their projects need;
   the only things Projections downloads are its own CI artifacts (`--ci`). Any
   exception needs a very high bar: it's a security concern, and it breaks
   against private package feeds and registries. For renderers, a build reads
   third-party packages only from an installed `node_modules` that matches the
   lockfile's versions and integrity, and fails with an actionable message
   otherwise. Downloading is revisited only if real users hit "past revision,
   not installed".

## Still open

1. **Rolldown or Oxc and Lightning CSS.** Linked into the CLI, Rolldown and
   Lightning CSS add 12.6 MB (+26%) to the binary and 3.4 MB (+36%) to the
   download; Oxc and Lightning CSS add 5.5 MB (+11%) and 1.5 MB (+15%) but leave
   linking to us
   ([side by side](#rolldown-or-oxc-and-lightning-css-side-by-side)).
2. **The toolchain.** Rolldown 1.5.1 and Oxc 0.163 need rustc 1.98 or later;
   Rolldown 1.3.2 (with `oxc_resolver` pinned) and Oxc 0.158 build on the pinned
   1.97.1.
