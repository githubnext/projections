---
section: renderers
---

- **The `api` renderer draws every change past its 500-row cap, and a declaration's attributes after its signature** (#499). A comparison with more rows than the cap now always draws each changed declaration with the declarations containing it, instead of cutting the list in ID order and counting changes it never drew. Attributes (`data.attributes`, such as an operation's security or an extension) follow the signature and mark their changes in place; quiet ones (a type's `format` or `pattern`) are muted. In a comparison without a compatibility classification the change status is a column after the signature rather than a line under it, signatures wrap between parameters, and a value added to or removed from a union of hundreds marks only that value.
- **The `api` renderer draws a long list compactly** (#499). In a list of more than 30 rows, rows sit closer and a nested declaration, such as a schema's property or an enum's value, is named by its qualified name (`Pet.id`) on one line instead of its label with the qualified name under it, so a change touching dozens of properties is about half as tall.
