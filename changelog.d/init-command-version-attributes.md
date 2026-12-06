---
section: fixes
---

- **`init` drops the old extractor's version attributes when `--command` or a starter replaces it**. Replacing a built-in dependency extractor kept its `presentation.versionAttributes`, so `explore --sweep` could count the new projection's changes to those attributes as version-only. A built-in replacement already brought its own list; a command or starter now removes it, and the definition's other presentation settings stay.
