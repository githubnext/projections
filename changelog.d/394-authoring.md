---
section: authoring
---

- **Extractors import `@githubnext/projections-sdk/extractor`** (#394). The package formerly named `@githubnext/projections` has been renamed `@githubnext/projections-sdk`, and the CLI now gives custom extractors run with `node` the extractor helpers under the new specifier. The former specifier, `@githubnext/projections/extractor`, still resolves to the same module, so extractors committed before the rename keep working, including when a comparison runs one from an older revision. Update imports in new and edited extractors to the new name; an extractor that installs the package itself must also rename the dependency in its `package.json`. The package was never published to npm under its former name.
