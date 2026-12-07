---
section: fixes
---

- **`typescript-public-api` keeps an optional member declared `never`** (#PR). `unstable_promise?: never` was printed `unstable_promise?: undefined`, because TypeScript types the member as `undefined` alone once its optionality adds `undefined` to `never`. It's now printed as declared.
