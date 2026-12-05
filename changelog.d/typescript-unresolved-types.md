---
section: fixes
---

- **`typescript-public-api` names the unresolved types it fails on** (#PR). An unresolved type in the public API fails the extraction, but where TypeScript reported no error for it (in a declaration file `skipLibCheck` skips), the failure listed no diagnostics and didn't say what to fix. It now names each unresolved type and the file and line that write it, for example `` `Missing` (index.d.ts:3) ``.
