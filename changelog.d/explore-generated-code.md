---
section: fixes
---

- **`explore` keeps a TypeScript package that imports generated code out of the monorepo's grouped proposal** (#PR). A package whose public API imports a file Git doesn't list, such as a Prisma client that `prisma generate` writes to a gitignored directory, failed every revision of the one `typescript-public-api` proposal for all of a monorepo's packages, the healthy ones included. Such a package now gets its own proposal with a need to generate that file in a prepare step, naming its generating script when it has one, and so does a package that needs another package built first; the others are grouped and extract.
