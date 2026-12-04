---
section: fixes
---

- **`--definition-revision` applies that revision's environment file too** (#PR). Extracting a past commit with `--definition-revision working-tree` used that commit's `environment.json` (its prepare steps and workspace strategy) and ignored an uncommitted one in the working tree, although the environment is part of the definition. Placement and the extraction cache key now read the environment file from the revision that supplies the definition, the same one the definition comes from.
