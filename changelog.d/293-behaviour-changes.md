---
section: behaviour-changes
---

- **On macOS and Linux, `\` in a path is a file-name character, not a separator** (#293). The extractor SDK used to read `\` as `/` in every path it resolves, including paths in a definition's `inputs`. Now only Windows does. A definition written with `\` separators, such as `"root": "src\\app"`, needs `/` instead.
