---
section: fixes
---

- **A release no longer leaves out the notes of a change merged while it was being cut** (#PR). A pull request that changes the release version now fails CI, and leaves the merge queue, while any fragment remains in `changelog.d/`, so a fragment that merges after the release's bump is folded into its notes (run `npm run tools -- version <version>` again) instead of waiting for the next release's.
