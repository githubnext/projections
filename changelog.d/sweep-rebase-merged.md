---
section: fixes
---

- **A sweep of a rebase-merged history says that its changes are commits, not pull requests** (#PR). A rebase merge leaves no merge commit and no `(#N)` in the subject, so every change in such a sweep had no pull request number, and a pull request of several commits was swept commit by commit without saying so. When none of the swept commits names a pull request, `explore --sweep` and `adopt --bookmarks` now add a note (`notes` in JSON) saying the branch looks rebase-merged and that each change is one commit.
