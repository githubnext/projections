---
section: fixes
---

- **Lockfile readers write a value as the lockfile has it, even one that starts with U+E000** (#2066). The nine `*-dependencies` built-ins wrote a name or version of exactly the private-use character U+E000 followed by digits as a number, such as `{"exactNumber": "123"}` for a `composer.lock` version. They now write it as the string it is.
