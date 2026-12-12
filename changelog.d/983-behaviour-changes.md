---
section: behaviour-changes
---

- **`projections compare` words a comparison without changes differently** (#895). Its text said `No changes.`, and the agent's `compare` tool `No changes: the projection is the same on both sides.`. Both now say what the projection tracks, such as `No workflow changes. Both revisions present the same items.` A script that matched the old text should read `--json` instead, whose `comparison.changes` is empty.
