---
section: fixes
---

- **`typescript-public-api` keeps a tsconfig's global type packages when entry points narrow its program** (#PR). With `inputs.entrypoints`, a tsconfig's program holds only its entry points and its own ambient declarations, so a global type package that only a test file loaded (`@types/node`, when `types` doesn't list it) was dropped, and sources using its globals failed with `TS2318: Cannot find global type AsyncDisposable`, though `tsc -p` compiles them. The narrowed program now keeps the ambient type packages the tsconfig's whole program loads; they add globals, never declarations to the API. This fixes trpc revisions before trpc/trpc#8118.
