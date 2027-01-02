---
section: behavior-changes
---

- **A built-in refuses a `\` in a glob its definition declares** (#2291). Kubernetes' `inputs.exclude` and Helm `inputs.helm.values` wildcards, Tetragon's `workloadPaths`, `crdPath`, `paths` and `helm.values`, django-migrations' `inputs.apps` and `inputs.exclude`, agentic-workflows' `inputs.groups` and `inputs.classes`, the TypeScript built-ins' wildcard entry points, and NuGet's `inputs.projects` and `inputs.assetsPaths` now fail with "Use / to separate the folders of a declared path", where a pattern with a `\` used to match nothing. Write these inputs with `/`, on every system.
