---
section: behaviour-changes
---

- **A sweep sets version bumps apart only where the definition names its version attributes** (#399). `projections explore --sweep` used to mark any change that only moved version-like strings as `versionOnly`, in any projection. It now does so only for projections whose definition sets `presentation.versionAttributes`. Projections that `projections explore` proposes or `projections init` writes for the built-in dependency and GitHub Actions extractors include the field. To keep dependency or action bumps from counting in a sweep's ranking, add the field to a definition you already adopted, for example `"presentation": {"versionAttributes": ["version", "resolved"]}` for `workspace-dependencies`, as its [page](docs/builtins/extractors/workspace-dependencies.md) shows. Extractions, comparisons and checks are unaffected.
