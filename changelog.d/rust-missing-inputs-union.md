---
section: fixes
---

- **The Rust extractor SDK keeps the missing inputs an extractor gives** (#PR). `Context::finish` (and so `serve`) replaced an extraction's own `missingInputs` with the inputs the context recorded as missing whenever it recorded any, so an extractor that named `schema.sql` itself and then checked a `config.yml` that doesn't exist reported only `config.yml`. It now writes their union in byte order, as the TypeScript, Python and Go helpers do, and the shared helper cases (`packages/schemas/fixtures/extractor-helpers.json`) hold all four SDKs to it. Every SDK leaves a `missingInputs` that isn't an array of strings as given, for the runner to report: the TypeScript and Python helpers used to fail with an unrelated sorting error when one held something other than a string.
