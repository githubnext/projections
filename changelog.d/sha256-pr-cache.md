---
section: fixes
---

- **`projections pr` works on SHA-256 repositories**. The pull request cache was always created with Git's default SHA-1 object format, so fetching a SHA-256 repository's 64-character commit IDs failed with `couldn't find remote ref`. The cache now uses the format the PR's commits imply, and pull request listing and revision names accept 64-character commit IDs too. Thanks to @gavinritchie for the fix.
