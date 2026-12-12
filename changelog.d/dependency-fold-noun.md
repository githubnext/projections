---
section: fixes
---

- **The dependency graph counts a fold of removed packages as packages** (#PR). The graph draws an npm workspace's installed `external-package`s as packages and its members as workspaces, but a fold of a dozen or more cards removed (or added) together worded its count by the drawn kind in the summary bar's words, where `package` is the members' extracted kind: a workspace whose members are all `package`s labeled a fold of 14 removed installed packages "14 workspaces removed". A drawn kind now takes the words of the one kind its cards were extracted as (the definition's noun for it, else the renderer's), and where that can't say, as for a Cargo `package` drawn both ways, the graph's own words for a workspace or a package.
