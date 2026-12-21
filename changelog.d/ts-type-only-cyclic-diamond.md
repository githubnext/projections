---
section: fixes
---

- **`typescript-public-api` type-only re-export traversal runs in linear time on cyclic diamond chains** (fixes #1535). Replaced the active-stack/memo split in `isTypeOnlyExport` with a per-walk `visited` set so a back-edge inside a chain of `export *` diamonds visits each `(module, name)` pair once instead of doubling per level.
