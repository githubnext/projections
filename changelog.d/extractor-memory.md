---
section: behaviour-changes
---

- **A built-in extractor's process may hold at most 4 GiB of memory** (#extractor-memory). The runner measures each built-in extractor's own process as it runs (its physical footprint on macOS, resident set on Linux, private bytes on Windows) and stops one that holds more: its extraction fails, naming the extractor, the ceiling and how to raise it, and the rest of the run continues. No built-in comes close on its fixtures (the largest holds 39 MiB), and the tools a built-in starts aren't counted. `PROJECTIONS_EXTRACTOR_MEMORY_BYTES` sets another ceiling, in bytes. This bounds the memory of built-ins' conventions, whose CEL hooks run in that process. See [Extractor memory](docs/runner/execution.md#extractor-memory).
