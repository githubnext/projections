---
section: behaviour-changes
---

- **go-dependencies requirements carry their versions** (#495). Each `depends-on` relationship from the module now has `data.version`, the version go.mod requires. Comparing an extraction made before this release with one made after shows every requirement modified once: re-extract both sides (or both revisions) with this release.
