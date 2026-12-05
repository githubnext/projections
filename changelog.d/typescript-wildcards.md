---
section: fixes
---

- **`typescript-public-api` reports a wildcard export's declarations once** (#PR). A `./*` export reached every module in the package, so a large package's extraction could pass the 8 MiB document limit, and a declaration that several modules re-export was reported once per module, so one change showed up several times. Each declaration is now reported once: under a subpath of its own when one exports it, else under the wildcard subpath of the module declaring it. Tests and files in tests or tooling directories under the pattern are left out. `inputs.entrypoints` accepts a pattern (`{"./*": "src/*.ts"}`), and `projections explore` proposes that one entry instead of listing every module.
