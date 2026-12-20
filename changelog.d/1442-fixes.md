---
section: fixes
---

- **The .NET extractor SDK reads the runner's file list on Windows** (#1442). `Request.Files()` (and the generations it keeps) read the temporary files the runner hands an extractor while the runner still holds them open, which a plain .NET read refuses on Windows as being used by another process.
