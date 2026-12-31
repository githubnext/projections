---
section: behaviour-changes
---

- **`--theme` takes only a theme** (#2089). `--theme light`, `dark` or `light,dark` is refused with a hint to use `--color-mode`: the deprecated alias is removed, and so is the CLI service thumbnail's `theme=`, now `color-mode=` alone. See [color modes and themes](docs/concepts/themes.md).
- **`view screenshot --json` writes version 1 of `projections.screenshot`** (#2089). It reports the color mode drawn as `colorMode` and no longer as `theme`; see the [`cli/screenshot` v1 schema](docs/reference/schemas/cli-screenshot-v1.md).
- **The embedding bridge's `theme` message takes a theme seed, `seed`** (#2089). `{colorMode, seed?}` takes `light`, `dark` or both, each with the colors and font families `--theme` takes, and an artifact that takes it lists the `theme-seed` capability. `colors`, `tokens` and the `theme-colors` capability are removed: send `seed: {[colorMode]: colors}` where you sent `colors`. See the [bridge contract](docs/contracts/embedding-bridge.md#theme).
- **The GitHub Action's image indexes name each image's color mode `colorMode`** (#2089). `snapshots.json` is version 1, and lists `colorMode` where it listed `theme`; a script that reads it reads `colorMode`. See [saved documents](docs/contracts/saved-documents.md).
