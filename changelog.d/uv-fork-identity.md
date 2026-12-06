---
section: fixes
---

- **python-dependencies keeps a kept `uv.lock` fork's ID when another fork is dropped** (#PR). When uv locks a package at several versions at once, the highest version is now `package:<name>` and each other copy is named by its own version line, so dropping the fork for an older Python shows only that copy as removed, not the kept version as a major upgrade beside a removal. The plain ID used to go to the copy most packages depended on, the lowest version on a tie.
