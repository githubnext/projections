---
section: fixes
---

- **`projections explore` proposes TypeScript APIs that extract in large monorepos** (#PR). Packages whose tsconfigs include more than 1,000 sources between them now keep one proposal each, rather than one grouped proposal that ran out of memory or time on every revision. A pattern export that reaches more than 64 modules (such as `./*` exporting every source file) is no longer expanded into an entry point for each. The proposal lists the package's other exports and needs the modules that are its API named in `inputs.entrypoints`. Modules a pattern reaches under several export conditions, or that are already another export's source, are listed once. A `build` need is now dropped once a prepare step declared in `.github/projections/environment.json` builds the package, since that step builds it in every revision a comparison reads.
