---
section: fixes
---

- **`github-agentic-workflows` writes a lock's compiler version as its header has it, even one that starts with U+E000** (#2072). A compiler version of exactly the private-use character U+E000 followed by digits was written as a number. It's now written as the string it is.
