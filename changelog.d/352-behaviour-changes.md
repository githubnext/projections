---
section: behaviour-changes
---

- **`typescript-public-api` fails only on errors that reach the public API** (#352). Type-checking errors in files that declare the public API, or unresolved types in a signature, still fail extraction. Other errors in the program, like a test or command importing a dependency version not in the checkout, are printed as a warning and listed in `metadata.limitations` instead.
