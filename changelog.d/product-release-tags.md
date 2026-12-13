---
section: fixes
---

- **Release comparisons prefer product tags**. When product and Go module tags coexist, the viewer chooses bare version tags rather than path-prefixed module tags; repositories with only module tags still work.
