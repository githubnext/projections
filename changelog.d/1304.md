---
section: fixes
---

- **Pull request comparisons compare with the commit the merge commit merges into** (#PR). GitHub keeps listing a pull request's old `base.sha` until the pull request is updated, even after the base branch moves on and GitHub remakes the merge commit. The pull request workflow trusted that value, so the comment and the pull request artifacts compared with an older base commit and counted the base branch's newer changes as the pull request's own. A push to the base branch could also skip the pull requests waiting on it. The workflow now reads the base from the merge commit itself.
