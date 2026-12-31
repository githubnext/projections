---
section: behaviour-changes
---

- **Projections no longer reads the flat definition layout** (#1563). A definition directly in `.github/projections` or `.projections` (`<id>.json`, with `<id>.rules.yaml` and `<id>.rules.test.yaml` beside it), deprecated since 0.5.0, used to load with a warning. Now each such `.json` file is an invalid definition that `list`, `check` and every command naming its projection report, and its `<id>.rules.yaml` is no longer read. Run `projections migrate` (`--dry-run` first to preview) to move each projection's files into its own folder, `<id>/projection.json`, with its rules and comparator files beside it. If the folder already defines the projection, delete the flat file. The VS Code extension no longer opens or validates flat files as definitions. See [the flat layout](docs/contracts/definitions.md#the-flat-layout).
