---
section: fixes
---

- **A package installed under an alias says the name it is imported as** (#PR). An npm alias (`"web-vitals-soft-navs": "npm:web-vitals@6.2.1"`) beside the package itself drew two `web-vitals` cards in the `dependencies` graph, which read as one package installed twice; the alias was only in the dependency's `data.alias`. The aliased package's card now says `imported as web-vitals-soft-navs` under its name (`also imported as …` when another dependent uses its own name), as does a workspace member a pnpm or Bun `workspace:` alias installs. Extractions, IDs and labels are unchanged.
