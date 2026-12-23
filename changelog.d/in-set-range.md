---
section: fixes
---

- **The dependencies renderer no longer badges a version-less package Modified when its declared ranges stay the same** (#PR). A package without a resolved version shows the ranges its dependents declare, and a declaration added, removed or updated still modified it when its range was one the package was already declared with, as when several packages add `ocaml >= 4.14` beside one that already requires it. The card read the same ranges on both sides, badged Modified and counted as changed otherwise. Now a package is modified only when the set of ranges it is declared with changes; the declaration's own change shows on its edge.
