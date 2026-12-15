---
section: authoring
---

- **`presentation.kinds.<kind>.fields.<field>.phrase` says how a relationship's changed field reads** (#1035). A phrase of 1 to 64 characters, such as `{"dependencies": {"fields": {"version": {"phrase": "requires"}}}}`, used exactly as written: a graph diff card then reads the change as the card the relationship comes from, the phrase and the values (`@acme/web requires ^5.1.0 → ^5.2.0`). Without one the card keeps `← @acme/web version`. It replaces a built-in extractor's default phrase, and like the rest of `presentation` it stays out of the definition digest. Renderers read it from `init.projection.kinds` (`RendererKind.fields`), and the kit from `declaredFieldPhrase` and `DefinedFieldPhrases`.
