---
section: fixes
---

- **An interrupted checkout no longer locks a workspace** (#PR). When Git timed out or was cancelled while switching a workspace, it left `index.lock` behind and later runs failed with "Unable to create … index.lock: File exists" until you deleted it by hand. Projections now removes the lock if a switch fails; if a later run still finds a stale lock, it deletes it and adds a note to the comparison's limitations.
