---
section: authoring
---

- **Drawing data-driven colors, fonts and images** (#1612). A new section in [Develop a renderer](docs/guides/develop-a-renderer.md#data-driven-colors-fonts-and-images) shows how a custom renderer draws content whose look is the data: carrying the bytes in the extraction as `data:` URLs and base64, marking the subtree with `data-projections-off-system`, registering a font from its bytes with `FontFace`, and drawing images with `<img>`.
