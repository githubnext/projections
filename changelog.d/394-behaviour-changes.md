---
section: behaviour-changes
---

- **Extractors import `@githubnext/projections-sdk/extractor`** (#394). The package formerly named `@githubnext/projections` has been renamed `@githubnext/projections-sdk`. The CLI now gives custom extractors run with `node` the extractor helpers under `@githubnext/projections-sdk/extractor` only, so an extractor that imports `@githubnext/projections/extractor` fails to load until its import is updated. An extractor that installs the package itself must also rename the dependency in its `package.json`. The package was never published to npm under its former name.
