---
section: behaviour-changes
---

- **The CI artifact's manifest is version 1, with verifications in `verifications/<id>.json`** (#949). Its layout, and how much an artifact may hold, are one contract ([`packages/schemas/src/artifact.ts`](packages/schemas/src/artifact.ts)) that the Action writes by and the CLI reads by. Version 0 artifacts are still read. A tool that reads an artifact's files itself should take each document's path from its manifest entry, and accept [`artifact/v1.json`](packages/schemas/schemas/artifact/v1.json) manifests.
- **The Action checks an artifact before it uploads it** (#949). An artifact that exceeds what the CLI imports (60 projections, a 1 MiB manifest, a 320 MiB extraction, a 32 MiB verification) fails the step, and the new `artifact-profile` input names a destination's limits to check it against too, so an artifact that destination would reject is reported rather than published. See [Limits and profiles](docs/contracts/saved-documents.md#limits-and-profiles).
