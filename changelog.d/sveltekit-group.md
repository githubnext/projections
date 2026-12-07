---
section: fixes
---

- **A declaration bundle is read apart from the sources it was built from** (#PR). An entry point its tsconfig doesn't include, such as a dts-buddy bundle beside a package's sources, was checked in the same program as those sources, which import the ambient declarations the bundle copies, so a grouped definition failed with TS6200. It now has a program of its own, with the tsconfig's options. A package whose own sources merged into the bundle's modules is now read as people importing it read it: the bundle alone.
- **`explore` reads a declaration bundle with a global namespace as a bundle** (#PR). A dts-buddy bundle that ends with a global `declare namespace App { export … }`, as SvelteKit's does, was taken for a module, so subpaths it declares no module for (`./internal`) were still proposed.
- **`explore` keeps a large package out of a grouped `typescript-public-api` proposal** (#PR). Sources are now counted with the JavaScript a tsconfig reads (`allowJs`, `checkJs`), and a package with more than 250 keeps its own proposal, so a framework beside its small adapters no longer runs the group out of Node's heap.
- **`typescript-public-api` member IDs no longer encode their parent's ID twice** (#PR). A member's ID was its parent's ID percent-encoded again (`ts-api%3A%2540scope%252Fpkg%3A.%3AOptions:instance:name`); it is now the parent's ID followed by its own parts (`ts-api:%40scope%2Fpkg:.:Options:instance:name`).
- **`explore` says when the TypeScript 6 API is installed but not committed** (#PR). After you run the install it suggests, the need now says the working tree has it but the last commit doesn't, instead of asking for the install again.
