---
section: fixes
---

- **`xcode-modules` writes a value as the project or `Package.resolved` has it, even one that starts with U+E000** (#2079). A version or other value of exactly the private-use character U+E000 followed by digits was written as a number. It's now written as the string it is.
