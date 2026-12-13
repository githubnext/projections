---
section: behaviour-changes
---

- **Dependency cards name the version bump in every mode** (#1000). In animated and side-by-side views, a changed package's status and accessible name now say `Major upgrade`, `Minor upgrade`, `Patch downgrade` and so on, as Diff mode already did, instead of `Upgraded` or `Downgraded`. Checks or tests that match the old words on dependency cards need the new ones.
