---
section: renderers
---

- **A graph card's kind line says the definition's word for its kind** (#kind-line-declared-singular). Where a definition declares a noun for a kind (`presentation.kinds.<kind>.noun`), its cards' kind line and a boundary's heading say the singular, exactly as declared ("API route"), before the renderer's own word ("Route"); without either, the kind as written. Counts and folds already took this order. Kit: `useKindLabel(builtIn)` composes it for a kind line a renderer draws itself.
