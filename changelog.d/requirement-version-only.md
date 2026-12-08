---
section: fixes
---

- **`explore --sweep` counts a requirement that gains or drops a bound as version-only** (#000). Masking a version attribute's value masked each version in it but kept the bounds around them, so a requirement that gained one (`~> 0.1` to `~> 0.1, >= 0.1.14`, as a gem's lockfile requirement on another does when a one-gem bump moves it) still counted as a change: the sweep marked the bump `changed` rather than `versionOnly`, and `adopt` bookmarked it. A version attribute's value made only of versions and the syntax that compares, lists or ranges them (`>=1.2.0 <3.0.0 || ^4.0.0`, `1.0.0..<2.0.0`, `[1.0,2.0)`) now masks whole, as a single version does; one with no version (`*`) or anything else in it still counts.
