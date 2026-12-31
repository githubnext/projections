---
section: renderer-authors
---

- **Host core renames its theming names** (#2089). `ThemeSeedColors` is `ThemeSeedMode`, `shadcnRendererTokens` is `projectorRendererTokens` (the `shadcnPalette` alias is removed), and the embedding bridge's `embeddingTheme`, `embeddingThemeTokens` and `embeddingThemeColors` are replaced by `embeddingThemeSeed`. Renderers are unaffected: the renderer protocol's `theme {colorMode, version, tokens}` doesn't change.
