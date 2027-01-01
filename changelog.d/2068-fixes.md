---
section: fixes
---

- **`terraform-infrastructure` writes a value as the plan has it, even one that starts with U+E000** (#2068). A resource value of exactly the private-use character U+E000 followed by digits was written as a number. It's now written as the string it is.
