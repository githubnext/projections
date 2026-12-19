# Say where a renderer's output comes from

A renderer package's own `renderer.json`, beside its `package.json`, holds the
manifest's fields and says where the renderer's output comes from: built by a
command your own toolchain runs, or already there.

```json
{
  "format": "projections.renderer",
  "version": 0,
  "name": "outline",
  "title": "Outline",
  "handles": [],
  "build": {"command": ["npm", "run", "build"], "output": "dist"}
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

It takes the manifest's fields (`name`, `title`, `handles` and optionally
`comparisonModes`, `accepts`, `nouns` and `nests`, the built-in renderers it
runs nested) and exactly one of:

- `build: {command, output}`: an argv array run in the package's directory,
  never through a shell, and the directory it writes. It's your toolchain,
  whatever it is: `npm run build`, `pnpm --filter renderer build`,
  `make renderer`. Running it runs your code, so it will need trust, as a custom
  extractor does.
- `output`: output that's already there, a directory built some other way or a
  single HTML file for a renderer with nothing to build. Reading it runs
  nothing.

Paths are relative to the file and stay inside the package. The file's schema is
[`renderer-source/v0.json`](../reference/schemas/renderer-source.md).

## Building with Vite

How the renderer builds stays in your build config, where your dev server reads
it too. With Vite, `rendererConfig` reads the manifest's fields from
`renderer.json`, so you name only the view or entry and the rest of the build:

```ts
// vite.config.ts
import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-sdk/vite'
export default defineConfig(rendererConfig({view: 'src/view.tsx'}))
```

A renderer without React gives an `entry` of its own, and for JSX `jsx`:
`{importSource: 'preact'}` for a package's automatic JSX runtime, or
`{factory: 'h', fragment: 'Fragment'}` for classic JSX; absent, Vite reads
`tsconfig.json`. `styles` adds plain stylesheets the modules don't import.

The build writes to `build.output` (or a directory `output`), with a
`renderer.json` that has the manifest's fields but not `output` or `build`, so
hosts read the same manifest as before. Pass `{source: 'path/renderer.json'}`
when the file isn't in the current directory.

## What reads it today

The SDK's Vite integration reads it now. Definitions still name a renderer's
built output with `{"bundle": "<dir>/dist"}`; reading a package's
`renderer.json` and running its `build` from the CLI comes next, as the
[design](../design/renderers-from-source.md#getting-a-renderers-output)
describes.

Back to [Develop a renderer](develop-a-renderer.md).
