---
section: fixes
---

- **`typescript-public-api` writes a destructured parameter by its pattern, and an empty object type as `{}`** (#PR). `signPdf({ pdf }: SignOptions)` was written `signPdf(__0: SignOptions)`, the compiler's name for it, and `string & {}` was written `string & {  }`. A destructured parameter is now written as its declaration writes it, without its default values (`{ pdf, options: { level } }`, `[first, , ...rest]`).
