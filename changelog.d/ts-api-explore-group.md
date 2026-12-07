---
section: fixes
---

- **Grouped `typescript-public-api` checks each package under its own tsconfig** (#PR). With `inputs.tsconfigs`, an entry point its package's tsconfig doesn't `include` (a hand-written `index.d.ts` beside a tsconfig over `src`) was checked under the first tsconfig listed, so another package's options applied to it and errors its own `skipLibCheck` skips failed the whole group. Each entry point now belongs to the listed tsconfig nearest above it.
- **`typescript-public-api` reads an implicit `any` from an index without `noImplicitAny`** (#PR). A method that returns `this.args[index]` of an unconstrained type parameter is `any` to TypeScript when `noImplicitAny` is off, but the extractor reported it as a type that didn't resolve, with a `skipLibCheck` hint that didn't apply. It's now `any`, as TypeScript types it.
- **A dts-buddy declaration bundle extracts with its package's tsconfig** (#PR). `explore` no longer proposes subpaths whose types bundle declares no module for them (such as types-only internal subpaths), and the extractor leaves out of the bundle's program the tsconfig's ambient declarations that declare the same modules, which the bundle is built from, instead of failing with TS6200.
