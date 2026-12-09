---
section: fixes
---

- **A GitHub Actions bump that unifies or splits an action's refs is version-only** (#PR). `github-actions-jobs` lists each action a job's steps use once per ref, with how many steps use it, so a bump that brought `actions/cache` at `v5` and `v6` to `v6` everywhere changed that list beyond its refs, and `projections explore --sweep` counted it as a change (and `adopt` could bookmark it) instead of `versionOnly`. Version masking now merges a list's entries that are the same once their versions are masked, adding up their whole-number `count`, so moving refs (merging or splitting entries) is version-only, while a step added or dropped still counts.
