---
section: fixes
---

- **The Aspire app model extractor resolves calls chained with `?.` as it resolves `.` calls** (#PR). A call made with the null-conditional operator on a resource that a helper may return as `null`, such as `builder.AddConnector()?.WithParentRelationship(services)`, was listed in `metadata.unresolved` even though the relationship it makes was drawn. The extractor now reads `null` as an alternative that is no resource: the call is made on the remaining alternatives, its relationships are drawn as conditional, and nothing is listed as unresolved for it. A null-conditional operator whose `?` and `.` are written apart, as in a chain broken across lines, is now also read as member access; previously, the resources such a chain added were not drawn.
