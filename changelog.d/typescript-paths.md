---
section: fixes
---

- **`typescript-public-api` applies `paths` when only entry points are set** (#PR). When `inputs.entrypoints` was set without `inputs.tsconfig`, the extractor used a default program and aliases like `@/commands/config` didn't resolve. It now uses the nearest `tsconfig.json` above each entry point. `typesVersions` ranges written with `^`, `~` or a hyphen (`^5.0`, `~5.9`, `5.0 - 5.9`) are now read as the compiler reads them, so the table that applies is the one used.
