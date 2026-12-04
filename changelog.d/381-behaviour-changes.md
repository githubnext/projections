---
section: behaviour-changes
---

- **`typescript-public-api` extracts non-default export conditions as their own entries** (#381). When a `package.json` `exports` subpath has a condition such as `react-server`, `node` or `browser` that resolves to a different source file than the default, the extractor now records that surface as a separate entry labelled with the condition, for example `./query (react-server)`, instead of merging it into the subpath. Conditions that resolve to the same source as the default add no entry, and type (`types`) and format (`import`, `require`, `module`, `default`) conditions are still combined under the subpath, so packages without such conditions extract as before. Packages that have them gain the labelled entries in their next comparison, and `projections explore` names them in `inputs.entrypoints` when it proposes entry points. See [Export conditions](docs/builtins/extractors/typescript-public-api.md#export-conditions).
