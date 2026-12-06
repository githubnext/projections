---
section: fixes
---

- **`typescript-public-api` reads namespaces that declare types alone, and gives large programs more heap** (#PR). An exported namespace with types but no values (`export namespace JSX { export interface IntrinsicElements … }`) failed the extraction with "Types the public API uses didn't resolve", naming the namespace, a type its members extend through an import alias (`BaseJSX.IntrinsicElements`), or a type declared beside them, and advised installing dependencies. Such a namespace is now an export whose signature lists its members, and a name that resolves, as a namespace imported under an alias does, is never reported as unresolved. Node's heap for the extraction may now grow to three fifths of the machine's memory, at most 8 GiB, unless the definition sets `--max-old-space-size` in `NODE_OPTIONS`, so a monorepo's packages read together no longer run out of memory at Node's default.
