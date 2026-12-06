---
section: fixes
---

- **`explore --sweep` tells apart version attribute lists that joined to the same text**. Kept sweep results were keyed by the version attribute names joined with commas, so `["version,resolved"]` and `["version", "resolved"]` matched and a sweep could reuse cells marked `versionOnly` under the other list. The key now writes the names as a JSON array. This changes the key of every projection that sets `presentation.versionAttributes`; results kept by an earlier version are already not reused after an upgrade, so nothing else changes.
