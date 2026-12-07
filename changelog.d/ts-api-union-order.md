---
section: fixes
---

- **`typescript-public-api` writes union members and object properties in a stable order** (#PR). Conditional, mapped and other types the TypeScript printer writes listed union members, and a mapped type's properties, in the order the checker first met their types, so an unrelated edit could reorder them and report declarations it never touched as modified. They're now in text order, as other union members and object members already were. Expect a one-time change to the text of such declarations after upgrading.
