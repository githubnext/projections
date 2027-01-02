---
section: fixes
---

- **`openrewrite-data-tables` writes a value as its table has it, even one that starts with U+E000** (#2074). A version or other value of exactly the private-use character U+E000 followed by digits was written as a number. It's now written as the string it is.
