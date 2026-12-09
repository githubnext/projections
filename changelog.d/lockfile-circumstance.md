---
section: fixes
---

- **A failure blames only lockfiles that may pin what its extractor reads** (#PR). Any differing lockfile in the working tree, even a custom renderer's under `.github/projections/`, made every failed extraction of an older commit say its lockfiles differ and suggest prepare steps, a .NET build's or a shell command's included, and marked the extraction `approximate`. Now a lockfile counts only when it isn't under a definition directory, belongs to an ecosystem the extractor reads (each built-in says whose packages it reads; a custom extractor is known by its program, and a shell script may read any), and is at, above or inside its `execution.scope`. See [environments](docs/runner/environments.md).
