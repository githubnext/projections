---
section: fixes
---

- **`azure-what-if` writes a value and a reference's property path as the what-if result has them, even one that starts with U+E000** (#2069). A resource value or a referencing property's name of exactly the private-use character U+E000 followed by digits was written as a number. It's now written as the string it is.
