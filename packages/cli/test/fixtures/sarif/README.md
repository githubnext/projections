# SARIF fixtures

- `golden.sarif.json`: the SARIF log the CLI's emitter writes for a sample verification
  (`src/verification/sarif/tests.rs`; `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-cli sarif` rewrites it).
- `sarif-2.1.0.schema.json`: the SARIF 2.1.0 JSON Schema, unchanged, from
  [microsoft/sarif-sdk](https://github.com/microsoft/sarif-sdk/blob/6a6d630d29edf04cf4bb3066980d54026a2d7c7d/src/Sarif/Schemata/sarif-2.1.0.json)
  at `6a6d630d29edf04cf4bb3066980d54026a2d7c7d`, under its MIT license (`LICENSE`). `test/sarif.test.mjs` validates the
  golden log against it. Tests only: it is never shipped.
