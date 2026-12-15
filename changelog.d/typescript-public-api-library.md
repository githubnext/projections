---
section: authoring
---

- **Extend `typescript-public-api` with your own API conventions** (#PR). `typescript-public-api` is now built from its public library, `@githubnext/projections-sdk/extractors/typescript-public-api`: `analyze()` loads the project with its own compiler, and named passes (`entries`, `exports`, `declarations`, `members`) find its entry points, list what they export and draw each declaration and its members on a shared model of the API. A custom extractor composes a pass of its own before or after one of them, for example one that leaves out `@internal` exports and generated clients or marks `@beta` ones (`hasTag()`, `generatedSource()`), and runs it with `main()`; every item it keeps has the built-in's ID, so `api-compatibility` compares it as before. See [Extending](packages/extractors/typescript-public-api/README.md#extending). The built-in's extractions, failures and warnings are unchanged.
