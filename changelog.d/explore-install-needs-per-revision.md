---
section: fixes
---

- **`explore` and `doctor` keep an install need that only the working tree meets** (#PR). A `typescript-public-api` proposal's need for a compiler API (such as `@typescript/typescript6` beside TypeScript 7) and a `nestjs-di` proposal's need for `@nestjs/core` 9.3 disappeared once the working tree's `node_modules` had them, yet every revision a sweep or comparison reads installs its own packages from its lockfile, so trusted comparisons of older revisions still failed. The needs are now also judged by the versions the last commit's `package.json` files declare (pnpm `catalog:` ranges included), and stay listed, marked "installed only in this working tree", with a note that every revision needs the install: commit it, and declare a prepare step for revisions from before.
