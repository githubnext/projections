---
section: fixes
---

- **`mcp-server` writes what a server lists as it lists it, even a string that starts with U+E000** (#2073). A description or other string of exactly the private-use character U+E000 followed by digits was written as a number. It's now written as the string it is.
