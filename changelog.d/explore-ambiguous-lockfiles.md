---
section: fixes
---

- **`explore` says when `workspace-dependencies` can't choose a package manager** (#PR). A repository whose root has lockfiles for several package managers (`package-lock.json` and `bun.lock`, say) and no `packageManager` in `package.json` was proposed with no needs, and then every extraction failed with "Lockfiles for several package managers are present". The proposal now carries a blocking `configuration` need in the extractor's own words, naming the lockfiles and saying to set `packageManager` in `package.json` or `inputs.packageManager`; `projections doctor` reports it for an adopted definition too.
