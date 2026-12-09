---
section: fixes
---

- **A grouped `typescript-public-api` read one package at a time gets a fresh timeout** (#PR). When a group ran out of memory read together, its packages were read one at a time within what was left of `execution.timeoutMs`, after the attempt that ran out of memory had used much of it (82 s on excalidraw). The extractor now fails asking to be run again reading apart, and the runner runs it once more with a fresh timeout of the same size; a run that still runs out of time says which package it was reading. Extractors can ask for the same with a failure whose first code is `retry-apart` (see [reading apart](docs/contracts/extractors.md#reading-apart)).
