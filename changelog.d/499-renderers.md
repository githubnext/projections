---
section: renderers
---

- **The `api` renderer draws every change past its 500-row cap, and a declaration's attributes after its signature** (#499). A comparison with more rows than the cap now always draws each changed declaration with the declarations containing it, instead of cutting the list in ID order and counting changes it never drew. Attributes (`data.attributes`, such as an operation's security or an extension) follow the signature and mark their changes in place; quiet ones (a type's `format` or `pattern`) are muted. In a comparison without a compatibility classification the change status is a column after the signature rather than a line under it, signatures wrap between parameters, and a value added to or removed from a union of hundreds marks only that value.
