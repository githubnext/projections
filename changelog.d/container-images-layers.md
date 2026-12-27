---
section: built-ins
---

- **`container-images` shows the layers and size of a base image pinned by digest**. With `manifestsPath`, a folder of the repository holding each image's manifest as `sha256/<hex>` (as `crane manifest` writes it), each stage's `builds-on` shows the manifest's media type, its layer count and their compressed size, and for a multi-platform image its platforms and the layers of the one the stage's `--platform` names; reading them runs nothing, fetches nothing and needs no `--trust`. A manifest is used only when the sha256 of its bytes is the pinned digest, and nothing else the registry says reaches the extraction. An image pinned by tag shows no layers. See [Layers and sizes](docs/builtins/extractors/container-images.md#layers-and-sizes).
