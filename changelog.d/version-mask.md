---
section: fixes
---

- **Sweeps treat Ruby patchlevels and Go toolchains as versions** (#PR). The version mask that tells a version-only change apart missed Bundler's Ruby patchlevel (`ruby 3.4.4p34` to `ruby 3.4.13p195` in `RUBY VERSION`) and Go's toolchain line (`toolchain go1.24.2`), so a Ruby or Go upgrade counted as a structural change: `bundler-dependencies` or `go-dependencies` could read as `rare`, and `adopt` bookmarked the upgrade. Both are now masked like any other version. `adopt` also no longer bookmarks a change that only moved versions, and says so when that is all a projection showed.
