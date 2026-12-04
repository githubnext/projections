---
section: authoring
---

- **The renderer starter has no non-null assertions** (#PR). The custom renderer `projections init` writes used `!` in four places, which Biome's and typescript-eslint's recommended rules flag. It now checks for missing values instead, and a test keeps the starter's TypeScript free of `!`, `as any` and `@ts-ignore`.
- **The authoring guide says to match the repository's style and registry** (#PR). After `projections init`, run the repository's own formatter and linter on the files it wrote (they use two-space indentation and single quotes, which may not be the repository's style). Install the custom renderer, a separate npm package that doesn't read the repository root's `.npmrc`, through the registry the repository configures. The create-projection brief's scaffold step says the same.
