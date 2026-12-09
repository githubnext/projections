---
section: authoring
---

- **explore hints an `ecto-schema` proposal by the files that declare a schema** (#PR). Its built-in relevance default is every `.ex` file under a `lib` directory, which in an Elixir application matches nearly every change (265 of hexpm's 337 in 120 days), so `explore --sweep` sampled 20 unrelated changes and missed four that changed the schema. explore now writes the files that declare a schema (`schema "…"` or `embedded_schema`), with the migrations, into the proposal's `relevance`. A schema in a file added later is reached through the sweep's sample outside the hints, which reports it (`changedOutsideHints`).
