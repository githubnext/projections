---
section: fixes
---

- **`typescript-public-api` no longer prints compiler ids or host paths for a value's own type** (#PR). A method keyed by a unique symbol in a declaration file, such as Node's `[EventEmitter.captureRejectionSymbol]`, was printed as `__@captureRejectionSymbol@3821`, whose id shifts with unrelated edits; it is now its signature. `typeof globalThis` was expanded into every global, which embedded installed packages' paths and failed the extraction for naming a host directory; it is now written `typeof globalThis`, and a class's constructor `typeof` the class. A pattern export (`"./*"`) no longer treats an ambient `global.d.ts` as a subpath, which failed with "not an external module".
