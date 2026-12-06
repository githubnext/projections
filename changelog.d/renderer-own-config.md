---
section: renderer-authors
---

- **A renderer inside a repository builds with its own configuration, never the repository's** (#PR). A custom renderer's Vite build looked for a PostCSS configuration from its directory up, so in a repository with its own (a Tailwind `postcss.config.cjs`, say) it loaded that and failed, because the renderer doesn't install those plugins. `rendererConfig` now has PostCSS read the renderer's own configuration or none, and `.env` files read from the renderer's directory, unless its Vite configuration sets `css.postcss` or `envDir`. Upgrade a renderer's `@githubnext/projections-sdk` to this version to get it; its `vite.config.ts`, which spreads `rendererConfig`, needs no change.
