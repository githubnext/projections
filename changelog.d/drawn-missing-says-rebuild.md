---
section: fixes
---

- **A renderer that doesn't say what it draws is told why and how to fix it** (#drawn-missing-says-rebuild). A custom renderer bundle built with an SDK before 0.4.0 fails the `drawn-reported` check, and its host shows a renderer diagnostic. Both messages, and `adopt`'s note for such a renderer, now say the bundle was most likely built with a renderer SDK before 0.4.0 and must be rebuilt against the current SDK. A bundle doesn't record the SDK it was built with, so the message names the likely cause rather than a detected one.
