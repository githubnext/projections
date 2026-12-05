---
section: behaviour-changes
---

- **A sweep's `signal` can be `partial` or `failed`** (#420). In `explore --sweep --json`, the agent `sweep` tool and the Explore view, a projection that failed on some changes reads `partial` and one that failed on every change `failed`, where they used to read `quiet`, `unknown` or another signal. A sweep also now covers every first-parent change (squash merges as well as merge commits), so its changes can differ from before on a branch that mixes the two. Scripts that match on `signal` should handle the two new values.
