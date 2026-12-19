---
section: renderer-authors
---

- **A new advisory check, `still-controls`, finds controls drawn in a still image** (#1450). `projections check` draws your renderer static (`RendererEnvironment.medium: 'static'`) and warns about any visible button, link, form field or opening control left. Wrap your own controls in the SDK's `Interactive`, with a `still` form where their words matter, and the layout reflows around them; the kit's folds, tables, graph cards and generated views already do. See [Still images](docs/guides/still-images.md).
