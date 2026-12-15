---
description: The one npm package for renderer authors
icon: package
---

# @githubnext/projections-sdk

Write [Projections](https://github.com/githubnext/projections) renderers: the
renderer side of the frame protocol, the renderer kit, the Vite build, the
built-in renderer checks and the document types, in one package.

A renderer presents a projection's extraction, or a comparison of two, inside a
sandboxed frame that a Projections host (the Inspector, a pull request page, an
editor) gives it. Start one with the CLI, which scaffolds a package that depends
on this one, with its checks wired in:

```sh
projections init service-map --renderer custom
cd .github/projections/service-map/renderer
npm install
npm run dev          # a development server with hot updates
npm run workbench    # its scenarios in the fixtures workbench, in a browser
npx playwright install chromium
npm test             # builds, then runs the renderer checks on every scenario
```

<!-- prettier-ignore -->
| Entry | Contents |
|---|---|
| `@githubnext/projections-sdk/kit` | The renderer kit, framework-free: the comparison model, step timeline and staged motion, graph layout, diff mode, change status, palettes and presentation helpers. It imports no React |
| `@githubnext/projections-sdk/kit/react` | The kit's React half, the default path: `mountRenderer`, React components for cards, names, identifiers, change marks and the diff view, the graph canvas, layout components and hooks |
| `@githubnext/projections-sdk/kit/base.css` | The kit's base styles, plain CSS for any renderer under a `.pk` root (they include the icon tokens) |
| `@githubnext/projections-sdk/kit/react.css` | The base styles and the kit's React components' styles |
| `@githubnext/projections-sdk/renderer` | The frame protocol client (`connectRenderer`, `applyEnvironment`, `afterPaint`), presentation and interpolation helpers, interactions and rings, and GitHub Linguist languages. It imports no React |
| `@githubnext/projections-sdk/renderer/react` | The React hooks (`useRenderer`, `useInteractions`) |
| `@githubnext/projections-sdk/renderer/icons.css` | Icon tokens, for a renderer that doesn't use the kit's styles |
| `@githubnext/projections-sdk/vite` | `rendererConfig` and `rendererBundlePlugin`: from your view module (`view: 'src/view.tsx'`), generate the entry that mounts it and build one self-contained `index.html`, `renderer.json` and `THIRD_PARTY_NOTICES.txt` (Node, build time) |
| `@githubnext/projections-sdk/testing` | Playwright fixtures and the built-in renderer checks in the real host frame (`expectScenarioToPass`, `checkScenario`, `openStage`), driving the fixtures workbench, `projections serve --stdio --fixtures` behind a loopback page (Node, test time) |
| `@githubnext/projections-sdk/schemas` | Types of every Projections document (`Extraction`, `Comparison`, `Definition`, …) and the constants and helpers that go with them |
| `@githubnext/projections-sdk/extractor` | For extractors (Node; Projections provides it to those it runs with `node`): `request`, with accessors such as `root` and `inputs`; `result` writes the extraction, items sorted; for [generated values](../../docs/design/generated-values.md), `basis`, `basisDigest` and `generations` |
| `@githubnext/projections-sdk/decomposition` | Typed passes, flow, entries and graph primitives for extractor libraries |
| `@githubnext/projections-sdk/decomposition/testing` | Conformance checks for additive extractor extensions (Node, test time) |
| `@githubnext/projections-sdk/extractors/effect-di` | The `effect-di` built-in's library: its analysis, passes, default composition and `main`, to compose a convention of your own on top (Node; [Extending](../extractors/effect-di/README.md#extending)) |
| `@githubnext/projections-sdk/extractors/nestjs-di` | The `nestjs-di` built-in's library: its analysis of the container Nest composes, passes, default composition and `main`, to compose a convention of your own on top (Node; [Extending](../extractors/nestjs-di/README.md#extending)) |
| `@githubnext/projections-sdk/extractors/typescript-public-api` | The `typescript-public-api` built-in's library: its analysis, its model of the public API, convention utilities (JSDoc tags, generated files, re-exports), passes, default composition and `main`, to compose a convention of your own on top (Node; [Extending](../extractors/typescript-public-api/README.md#extending)) |

React and react-dom are optional peer dependencies, for `/kit/react` and
`/renderer/react`: a renderer without React installs the package with Vite alone
and uses `/kit`, `/kit/base.css` and `/renderer`. Vite is a peer of `/vite`, and
Playwright (`@playwright/test`) an optional peer that only `/testing` loads.
`typescript` is an optional peer for the types of `/extractors/*`, which run the
examined project's own compiler. `/testing` and the
`projections-renderer-workbench` command (the fixtures workbench in a browser:
the scenarios in every comparison mode, the renderer checks, live reload and hot
updates from `npm run dev`) run the `projections` CLI: put it on `PATH` or set
`PROJECTIONS_CLI`.

The package is released with the CLI and has the same version. Install the
version that matches your `projections --version`. It isn't on npm yet: each
[GitHub release](https://github.com/githubnext/projections/releases) attaches it
as `githubnext-projections-sdk-<version>.tgz`, and a renderer depends on that
URL, as `projections init` writes it. If you can't download release assets,
build it from a Git submodule; see
[Install @githubnext/projections-sdk](https://github.com/githubnext/projections/blob/main/docs/guides/develop-a-renderer.md#install-githubnextprojections-sdk).

Documentation, from guide to API:
[develop a renderer](https://github.com/githubnext/projections/blob/main/docs/guides/develop-a-renderer.md)
and the
[renderer kit guide](https://github.com/githubnext/projections/blob/main/docs/guides/renderer-kit.md);
then the
[kit API](https://github.com/githubnext/projections/blob/main/docs/reference/renderer-kit.md),
the
[SDK API](https://github.com/githubnext/projections/blob/main/docs/reference/renderer-sdk.md)
and the
[contracts](https://github.com/githubnext/projections/blob/main/docs/contracts.md).

## Composing extractor libraries

Composable extractor primitives let a library expose typed facts and named
passes. Each library supplies its own analysis, default passes, reserved
namespaces and runner. `/extractors/effect-di`, `/extractors/nestjs-di` and
`/extractors/typescript-public-api` are three; each one's Extending section
([effect-di](../extractors/effect-di/README.md#extending),
[nestjs-di](../extractors/nestjs-di/README.md#extending),
[typescript-public-api](../extractors/typescript-public-api/README.md#extending))
shows a convention composed on top of it. A convention adds its own entries
before the library's reach pass:

```ts
import {Passes, type Pass} from '@githubnext/projections-sdk/decomposition'

interface Facts { readonly widgetNames: readonly string[] }
const classifyWidgets: Pass<Facts, string> = {
  name: 'classify-widgets',
  run(flow) {
    for (const name of flow.analysis.widgetNames) flow.addEntry('widget', name, name, {}, [name])
  },
}

// `defaults` and `PASS_REACH` are supplied by the future library.
declare const defaults: Passes<Facts, string>
declare const PASS_REACH: string
const extended = defaults.before(PASS_REACH, classifyWidgets)
```

`Passes` operations return new compositions and reject missing or duplicate
names. `run` awaits each pass, reports failures with their name, and draws
entries at the end. Use `Graph.draw` for IDs in your own namespace, and
`Graph.connect` for relationships. `Graph.entity` is the lower-level built-in
escape hatch; it does not enforce namespace ownership. `Flow.entry` likewise
lets a built-in add an entry in its reserved namespace; `addEntry` checks the
namespace for extensions. Repeated entries keep their first data and add new
steps. Each graph keeps the first item of a given ID within the same item type
and emits items sorted by ID. Entity and relationship IDs cannot collide;
relationship IDs cannot identify different endpoints or kinds. `Graph.connect`
accepts an explicit ID for parallel relationships, otherwise it derives one.
Data must be JSON objects.

`compose` from `/decomposition/testing` takes `builtIn` and `extend` callbacks
that each perform a fresh analysis and run. It validates extraction structure
and endpoints, checks preservation and repeats the extension for determinism,
isolates each run's subject observations, then returns both extractions and the
added IDs for assertions. Its optional `equivalent` callback is for documented
built-in-specific preservation exceptions. Domain-specific schema and vocabulary
rules remain the host's responsibility; run the host's checks as well.

## License

MIT. `vendor/linguist` is GitHub Linguist's language data, under its own MIT
license beside it; renderer builds attribute it in their notices.
