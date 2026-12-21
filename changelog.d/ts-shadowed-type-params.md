---
section: fixes
---

- **`typescript-public-api` distinguishes shadowed generic type parameters from inner bindings in rendered signatures and contract facts** (#1462, fixes #1453). When a generic method or function type redeclared a type parameter name from an enclosing generic class or signature (for example `Outer<T>.shadow<T>(inner: T)` returning `{ outer: this.outerVal, inner }`), both bindings previously printed as `T`, hiding changes between the outer and inner type parameters. A shadowed outer type parameter is now disambiguated by lexical shadow depth (`T#1`, `T#2`), while unshadowed and innermost type parameters keep their plain names (`T`). Thanks to @joefeser for the report and the fix.
