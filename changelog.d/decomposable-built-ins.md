---
section: authoring
---

- **Built-ins are decomposable** (#PR). Every built-in extractor and renderer is to be a thin composition of a public, typed library, so a team encodes its house conventions as a small pass of its own on top of a built-in instead of forking it, patching it or swapping its helper; declarative inputs are only sugar over the same passes. [Decomposable built-ins](docs/design/decomposable-built-ins.md) explains the rule, the anatomy of a decomposable built-in and the plan for the existing ones. `npm run check:built-ins`, part of `tools check --fast`, holds every new built-in to it, and the built-ins written before the rule are listed in `.built-ins.yaml`, a list that only shrinks.
