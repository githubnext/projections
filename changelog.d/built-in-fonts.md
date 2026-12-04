---
section: renderers
---

- **Pictures draw in Projections Sans and Projections Mono, the same on every machine** (#PR). The built-in renderers, the Inspector, the viewer and `--png` now draw text in two bundled fonts, modified versions of [Mona Sans](https://github.com/github/mona-sans) and [Monaspace Neon](https://github.com/githubnext/monaspace) under the SIL Open Font License 1.1, so a picture looks the same locally, in a browser and on a cloud machine with no fonts installed. The token set's `font-family` and `font-family-mono` start with them and keep their system fallbacks; a theme that sets its own families (VS Code, `--theme` seeds) still draws in those. Graph cards are a little wider for the monospace face's 0.62 em advance.
