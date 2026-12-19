---
section: authoring
---

- **Helpers for writing an extractor library in TypeScript** (#1357). `stageNames('shop', {AUDIT: 'audit'})` from `@githubnext/projections-sdk/extractor` makes an extractor's stage-name constants (`shop/audit`). The new `@githubnext/projections-sdk/extractor/options` reads the definition's `inputs` once against a schema written with TypeBox (`typebox`, whose schemas are JSON Schema), into typed options with their defaults, and names each problem (`inputs.tasks[0] must be string`). `@githubnext/projections-sdk/extractor/testing` adds `fixtureRequest` (a request for a fixture directory), `isolated` (an extraction with its own record of the subject) and `matchGolden` (golden files, rewritten with `PROJECTIONS_UPDATE_GOLDEN=1`). `result()` also takes an extraction `extraction()` built, so an extractor's `extract()` can return one that tests and `result()` both use, and `/extractor` exports the `Extraction` type.
