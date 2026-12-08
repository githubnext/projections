---
section: behaviour-changes
---

- **The OpenRewrite data tables extractor reads `sourceFile` paths from the repository's root by default** (#675). OpenRewrite's Maven and Gradle plugins, and Moderne's exports, write them relative to the Git repository's root, but the extractor read them relative to the definition's project, so a definition in a subdirectory placed every source file wrongly unless it set `"root": ".."`. Definitions that set `root` read as before; one whose tables' paths really are relative to its own directory now sets `"root": "."`.
