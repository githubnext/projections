---
section: fixes
---

- **`cachedChecks` rejects immediately when its signal aborts while hashing rules** (fixes #1541). `cachedChecks` previously checked `signal.aborted` only before `await sha256(rules)`, so an abort arriving while `crypto.subtle.digest` was in flight could still look up a cached entry or start a check with an already-aborted signal.
