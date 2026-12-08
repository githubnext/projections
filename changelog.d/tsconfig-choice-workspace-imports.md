---
section: fixes
---

- **`explore` chooses a `typescript-public-api` tsconfig by the imports it actually resolves** (#PR). An import that a tsconfig's `compilerOptions.paths` map to a file in a directory that detection skips by name, such as `src/vendor`, is now counted as resolved, so a package that imports its own vendored subpath is again proposed with the tsconfig whose paths resolve it rather than one that leaves the import pointing at unbuilt output. When two tsconfig files reach the same entry points, `explore` now also prefers the one whose `compilerOptions.paths` map the repository's other packages to their sources over one that needs them built first, unless a declared prepare step builds them; the proposal then needs no build.
