---
section: authoring
---

- **`projections check` says how much of each definition its catalogs word** (#1903). A projection with catalogs (`messages/<locale>.json`) gets a languages step: each locale and how many of the definition's texts (its title, description, nouns and field phrases) it words, and in `--json`, which it leaves to English. It never fails for a text left out, which a view says in English; a catalog with errors still makes the definition invalid.
