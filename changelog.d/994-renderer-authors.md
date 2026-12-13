---
section: renderer-authors
---

- **A renderer declares the nouns for its kinds in its build, and its manifest lists them** (#994). `rendererConfig({nouns})` takes the renderer's `DeclaredNouns`, plain data keyed by kind or by collection and kind (`entities:index`): a singular and plural noun, with `summary: false` for a kind it names but leaves out of the summary bar, or `false` for a kind it never draws. The build writes them into `renderer.json` as `nouns` (the [renderer manifest schema](packages/schemas/schemas/renderer/v0.json) and `parseRendererManifest` accept it) and, with `view`, passes them to `mountRenderer` unless the view's `options` give nouns of their own; with `entry`, pass the same object to `mountRenderer`. `parseDeclaredNouns` validates them.
