---
section: behaviour-changes
---

- **`--ci` is now `--remote`, and installing a commit's own Node packages needs it** (#1574). `--remote` lets Projections go online for what it can't compute on this machine: CI's extractions of a commit, as `--ci` did, and, with `--trust`, a commit's own Node packages when its lockfiles differ from the working tree's, which `--trust` alone used to install. Without `--remote`, such a commit borrows the working tree's packages and is labelled `approximate`, naming `--remote`; a workspace that already holds its install reuses it. `--ci` and the user configuration's `"ci": true` still work, with a warning, until a later minor release: use `--remote` and `"remote": true` instead. A checkout with no GitHub `origin` now extracts each commit here with a note rather than failing under `--remote` ([network use](docs/runner/network.md)).
