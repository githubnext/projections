---
section: authoring
---

- **The extractor SDKs state an extraction's fluency from the stages that ran** (#PR). In TypeScript, Python, Rust, Go, C# and Java, a pipeline stage says which facts it writes, running the pipeline records the facts of the stages that ran, and `fluency()` (each SDK's own name is in [extractor SDKs](docs/contracts/extractor-sdks.md#sdk-consistency)) gives the extraction's `fluency` and its `unrecorded` facts, so a stage a team leaves out leaves its facts unknown rather than read as their defaults ([fluency](docs/contracts/fluency.md)). Every SDK accepts `fluency` and `unrecorded` on an extraction, and `unrecorded` on an item. Rust's and Java's `Pipeline::run` now return the facts recorded.
