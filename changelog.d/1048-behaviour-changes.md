---
section: behaviour-changes
---

- **`workspace-dependencies` extractions record each installed package's `source` and `integrity`** (#1048, #1039). Every `external-package` the lockfile resolves gains `data.source` (`{kind, host?}`) and, where the lockfile records a hash, `data.integrity` (`{algorithm, fingerprint}`). A comparison between an extraction saved by an earlier release and one from this release shows every installed package modified once, with no source change (the earlier one records none); extract both revisions with the same release to compare only what changed. A rule that compares an `external-package`'s whole `data` sees the two new fields; a definition's `presentation.versionAttributes` needs no change, since an integrity that moves with a version still counts as a version change in a sweep. The extractor now also reads `.npmrc`, `bunfig.toml` and `.yarnrc.yml` for their registry settings alone, and lists `.npmrc` and `bunfig.toml` among its relevance hints.
