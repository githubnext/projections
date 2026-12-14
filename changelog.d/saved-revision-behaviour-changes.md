---
section: behaviour-changes
---

- **Viewers reject a saved extraction whose revision the CLI would reject** (#PR). The CLI has always required a saved `commit` revision to be clean with its full commit as its `ref`, and a `working-tree` revision's `ref` to be `working-tree`, but `loadArtifact` in `@githubnext/projections-engine/artifacts`, which the browser viewers use, checked only each field's shape, so a hand-edited extraction with `ref: main` opened in a browser and failed in the CLI. Both now apply the same rule from the engine, the new `validate-revision` operation (`engine.validateRevision`), and `loadArtifact` reports a breach as `ARTIFACT_PROVENANCE` at the revision's field. Extractions the CLI or the Action saved already follow the rule; only documents edited or written by other tools can be affected.
