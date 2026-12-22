---
section: behaviour-changes
---

- **Seven exported extractor helpers check their arguments as the matching inputs do** (#1595) (#1590). A custom extractor that calls them directly gets the built-in's guarantees: each runs the shared check its input uses, element by element, before it reads a file, resolves a path against the revision, runs a tool or returns early. A value the input rejects now fails as the input does, with its summary and the input's message as the first error (`inputs.namespace isn't a namespace: … First: inputs.namespace must be a nonempty string without NULs`), where it was accepted or failed later with another error. What the helper then reads or runs is still summarized as the built-in summarizes it. The built-ins' extractions don't change, since their values already pass through `options()`:
  - `mcp`: `from_configuration(cx, file, server)` checks `file` and `server` as `inputs.configuration`'s are.
  - `cargo-packages`: `resolve(cx, manifest, program)` checks them as `inputs.manifestPath` and `inputs.cargoPath` are, before Cargo runs.
  - `swift-packages`: `read(cx, root, mode)` checks and normalizes `root` as `inputs.root` is, and checks `mode` as its inputs are. Write `"."` for the project's root, which an empty `root` no longer means; `./x/` is `x`, as for the input.
  - `kubernetes`: `extract(manifests, namespace, pipeline)` checks `namespace` as `inputs.namespace` is, before the composition.
  - `tetragon`: `agent(model, root, path)` and `kernels(model, root, path)` check `path` as `inputs.agentValuesPath` and `inputs.kernelProfilesPath` are; `workloads(…)` checks `namespace` and then `patterns` as `inputs.namespace` and `inputs.workloadPaths` are.
