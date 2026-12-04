---
section: authoring
---

- **`explore` skips private packages nothing depends on** (#PR). A `private` package that declares types but that no package in the repository depends on, such as an app or a test suite, has no API anyone imports, so explore no longer proposes `typescript-public-api` for it. A private package other workspace packages depend on is still proposed. A pattern export's proposed entry points also leave out files that aren't modules, such as an ambient `global.d.ts`.
