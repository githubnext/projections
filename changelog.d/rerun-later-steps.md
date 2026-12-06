---
section: fixes
---

- **A prepare step after one that runs runs again** (#PR). A prepare step ran only when its own key changed, so a later step that amends what an earlier one writes (adding `@typescript/typescript6` after the install, as `projections explore` asks) was undone when the next revision's lockfile reran the install, and not run again. Once a step runs, every step after it now runs too, in the working tree and in workspaces. `projections doctor` reports such a step as stale and names the earlier step, and `projections prepare` says why it prepares it again.
