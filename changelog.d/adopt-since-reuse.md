---
section: fixes
---

- **`adopt --since` reuses the latest sweep's changes when it names the same window** (#PR). An `adopt --since` equal to the latest `explore --sweep --since` (`30d` and `30 days` alike) now looks for bookmarks across the very changes that sweep swept, from the window as it resolved it, while `HEAD` hasn't moved, as `adopt` without `--since` already did. Before, it resolved a relative window again, so once a change had aged out of it, `adopt` chose different changes and swept them again. A different `--since`, or one given after `HEAD` moved, is still resolved when `adopt` runs.
- **`adopt` reports progress only for the changes it sweeps** (#PR). It no longer counts the results it reuses from the latest sweep as swept (`Swept 1 of 20 changes` … `Swept 20 of 20 changes` before extracting nothing); its notes say once what it reused.
- **`adopt` says a window's changes were sampled** (#PR). After a sweep with `--since`, a projection that showed nothing is reported as showing no change in, for example, `the 20 changes sampled from the 1975 since 2026-11-06T00:00:00Z (--since 30d)`, not in the last 20 changes; the same goes for one that failed on every change.
