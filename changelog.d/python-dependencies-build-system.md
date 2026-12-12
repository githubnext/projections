---
section: fixes
---

- **`python-dependencies` shows a changed `requires-python` or build system** (#PR). The project entity recorded only its path and version, so raising `requires-python` from `>=3.11` to `>=3.11.5`, switching the build backend or adding a build requirement compared as no change. Each project now records `requiresPython` (from `[project] requires-python`, else Poetry's `python` constraint), `buildBackend` and `buildRequires` (the `[build-system]` table's `build-backend` and `requires`), and a change to any of them shows as a modified project with the field's old and new value. See [Python dependencies](docs/builtins/extractors/python-dependencies.md#what-a-comparison-shows).
