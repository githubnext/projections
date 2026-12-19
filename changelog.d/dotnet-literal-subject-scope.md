---
section: fixes
---

- **The .NET extractor SDK reports an out-of-scope literal anchor in `SubjectMatches`**. It used to report the subject as absent when the scope excluded the file. Include the path in the definition's scope. Wildcard patterns keep their existing behaviour. Thanks to @joefeser for the fix.
