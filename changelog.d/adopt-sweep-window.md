---
section: fixes
---

- **`adopt` looks for each projection's bookmarks across the latest sweep that finished with it** (#PR). `explore --sweep` recorded its range before it ran and replaced the last sweep's range and kept results, so a sweep that was stopped (`Interrupted after 0 of 5 changes, so the sweep concludes nothing`), or one of another projection with `-p`, decided where `adopt` looked for every projection's bookmarks: `Bookmarks are from the 5 changes the latest sweep swept (--last 5)` for a projection that sweep never tried, and that projection was swept again. A sweep's range is now recorded only once it finishes, and beside the earlier sweeps': each projection keeps the range and the kept results of the latest sweep that finished with it, and `adopt` looks across that range, or, for several projections swept separately, the newest range that swept any of them.
