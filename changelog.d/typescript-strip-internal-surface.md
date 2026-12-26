---
section: fixes
---

- **`typescript-public-api` follows the declarations left by `stripInternal`**. A removed setter no longer makes a public getter look writable, and stripped signatures, companion values and re-exports no longer contribute those hidden members to the public contract. Regenerate both sides of a comparison with the updated extractor.
