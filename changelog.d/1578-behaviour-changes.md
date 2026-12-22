---
section: behaviour-changes
---

- **A projection that asks a live service says so in its definition** (#1578). `azure-what-if` with `templateFile` and `terraform-infrastructure` planning a `directory` ask a cloud what it would do, so their definitions now need `"execution": {"network": true}` beside `--trust`; without it the run fails, saying what to add. Add it to such definitions, or read a saved result with `whatIfJsonPath`, `planJsonPath` or `planPath`. `projections explore` proposes them with it ([network use](docs/runner/network.md)).
- **`capabilities.network` says whether an extractor may use the network** (#1578). It used to be the definition's `execution.network` alone; now it is also true for a built-in whose tools reach a registry or a service with its inputs, unless the run is offline ([extractor contract](docs/contracts/extractors.md)).
