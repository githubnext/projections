---
section: authoring
---

- **`explore` proposes `typescript-public-api` using the tsconfig that covers each package** (#PR). Previously it always chose `tsconfig.json`, which can cover only build scripts or a repository-wide solution that runs out of memory. Now it checks the package's tsconfig files and any referenced by a solution tsconfig, picking the one whose `include` covers the entry points, then the one with the fewest tests. If an entry point is uncommitted build output not built from an included source, the proposal sets `inputs.entrypoints` to the matching source under `src/`, or reports that entry points are needed. Because 30 seconds is too short on a cold cache, proposals set `execution.timeoutMs` to two minutes plus a tenth of a second per included source, up to five minutes. In repositories using TypeScript 7's native compiler, proposals note that `@typescript/typescript6` is needed and give the command to add it.
