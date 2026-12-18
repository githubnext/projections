# Declare a renderer's build as data

Instead of passing options to `rendererConfig` in code, a renderer can declare
its build as data in its own `renderer.json`, beside its `package.json`, and
call `rendererConfig()` with no options:

```ts
// vite.config.ts
import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-sdk/vite'
export default defineConfig(rendererConfig())
```

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "outline",
  "title": "Outline",
  "handles": [],
  "runtime": "sdk",
  "entry": "src/main.tsx",
  "jsx": {"importSource": "preact"},
  "styles": ["src/outline.css"]
}
```

It holds the manifest's own fields (`name`, `title`, `handles` and optionally
`comparisonModes`, `accepts`, `nouns` and `nests`, the built-in renderers it
runs nested) and how to build the renderer, none of which assumes React:

- `runtime`: `react` for a renderer on the kit's React half, `sdk` for one on
  the framework-free SDK and kit, with or without a framework of its own, or
  `none`. Vite bundles everything either way; the field says what a host could
  supply instead.
- `view` (a React `View` the kit mounts, `runtime: "react"` only) or `entry` (a
  module that connects to the host itself, in any framework or none), as in
  `rendererConfig`.
- `jsx`: `{"importSource": "<package>"}` for that package's automatic JSX
  runtime (`react`, `preact`, …) or `{"factory": "h", "fragment": "Fragment"}`
  for classic JSX. Absent, Vite reads `tsconfig.json`.
- `styles`: plain CSS stylesheets to include besides those the modules import.
- `capabilities`: for a `view`, the capabilities its generated entry declares
  (`changeHighlighting`, `pace` and the flags).

Paths are relative to the file and stay inside the package. The build writes
`dist/renderer.json` without the build fields, so hosts read the same manifest
as before. The file's schema is
[`renderer-source/v0.json`](../reference/schemas/renderer-source.md).

Back to [Develop a renderer](develop-a-renderer.md).
