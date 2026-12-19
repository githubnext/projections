---
section: fixes
---

- **`projections check` no longer warns that a Node extractor reads files beside it when it imports a package it installs**. The "Reads through repository.root" step runs the extractor from a copy of the definition's own files, which didn't hold the `node_modules` the extractor's imports resolve from, so an extractor that imported, say, `@githubnext/projections-sdk/extractor/options` failed there and was blamed for reading outside `repository.root`. The copy now links the working tree's `node_modules` in the directories that hold the extractor's files and above them, as the extractor finds them in place.
