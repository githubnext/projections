---
section: authoring
---

- **An extractor's failure in its SDK's own words carries those words** (#1903). When the Rust or Node extractor SDK writes a failure report's summary itself (how a tool it ran ended, a pipeline stage that failed, or that the extractor failed, led by the `purpose` you gave the tool runner), the report's `failure` now also has `words`: the summary as messages of the SDKs' English catalog ([`packages/extractors/sdk/messages/en.json`](packages/extractors/sdk/messages/en.json)), each its ID and arguments, such as `[{"id": "sdk.purpose-failed", "args": {"purpose": "Reading the packages"}}, {"id": "sdk.tool-exited", "args": {"tool": "npm", "code": "1"}}]`, so a viewer can word it in their language. `summary` keeps the same English and stays required; a summary you report with `fail()` has no `words`. `projections.error`'s report carries them for `EXTRACTOR_FAILED`, and `cli/error/v0.json` gains `words` as an optional field.
