---
section: fixes
---

- **The TypeScript extractors accept a `typescript` installed through an npm alias** (#PR). A workspace that pins TypeScript 6 as `"typescript": "npm:@typescript/typescript6@^6"` installs that package under the name `typescript`, and `typescript-public-api` and `nestjs-di` rejected its manifest as invalid because it names `@typescript/typescript6`. They now use the aliased package at its own version, as `require("typescript")` does.
