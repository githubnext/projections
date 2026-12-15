---
section: fixes
---

- **The trust contract says repository code needs trust on every revision**. [The trust contract](docs/contracts.md#trust) still said code from the reviewed revision runs freely and only code a comparison's head supplies needs trust, which hasn't been the rule: a custom extractor, a built-in extractor that runs your toolchain, or a custom renderer needs `--trust` whichever revision supplies it, base, head or working tree, and trust doesn't change which revision's definition a comparison applies. [Security architecture](docs/guides/security.md) and [How it works](docs/guides/how-it-works.md) no longer call it head code either.
