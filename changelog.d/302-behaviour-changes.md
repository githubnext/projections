---
section: behaviour-changes
---

- **`adopt` bookmarks across the latest sweep's range** (#302). Without `--last`, `projections adopt` looks for bookmarks across as many changes as the repository's latest `explore --sweep` covered (for example `--last 45`), instead of always the last 20. Pass `--last N` to choose the range. Sweep signals also change: changes that only update versions no longer count, so some projections move from `rare` or `steady` to `quiet`.
