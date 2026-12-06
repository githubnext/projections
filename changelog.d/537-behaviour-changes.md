---
section: behaviour-changes
---

- **`openapi-spec` compares response headers** (#537). Each header a response declares is an attribute of its declaration, named for its status code and header (`500 header X-Correlation-Id`) and reading its type, after `required` or `deprecated` when it is, so adding, removing, retyping or requiring one is a change; a header's `format` and `pattern` are quiet attributes as elsewhere. An operation carries the headers of the responses it declares in place, and a shared response its own, so a header added to it shows once. Before, response headers were left out, and a change adding `X-Correlation-Id` to twenty operations' 500 responses compared as no change. Header descriptions stay out, as documentation.
