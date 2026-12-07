---
section: fixes
---

- **`typescript-public-api` writes an indexed access through a named type as it is** (#PR). `Options extends ClientOptions['options']` was written as the type at that key, every option type expanded inline, so adding one field to one of them modified every declaration that named `ClientOptions['options']` (43 in one trial) and drew a page too tall to render. A parameter's, property's, return or type parameter's type written that way is now kept as written, in signatures and contract facts.
