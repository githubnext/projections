---
section: authoring
---

- **The extractor SDKs share one contract** (#PR). Their constants, limits and protocol messages now come from one source, [`packages/schemas/fixtures/sdk/contract.json`](packages/schemas/fixtures/sdk/contract.json), which a third-party SDK can read too, and the concept table in the [extractor contract](docs/contracts/extractors.md#sdk-consistency) is generated from it. The Rust SDK now exports `PROTOCOL_VERSION` and `DEFAULT_SCHEMA`, as the other SDKs do. The Go SDK names a diagnostic's line or column that isn't a whole number from 1 the way the TypeScript and Python SDKs do (`A warning's line must be a whole number from 1, not -1`), rather than both at once.
