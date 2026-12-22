---
id: '0053'
title: A definition names a Starlark script with the built-in it composes
status: accepted
date: 2026-12-21
kind: decision
supersedes: []
superseded_by: []
keywords:
  - Starlark
  - script
  - scripts
  - extract.star
  - .star
  - extractor.script
  - extractor.builtin
  - builtin
  - scripted extractor
  - scripted built-in
  - ScriptedExtractor
  - definition
  - projection.json
  - inputs
  - passthrough
  - pass-through
  - options
  - sources
  - definition digest
  - openapi-spec
  - customize a built-in
paths:
  - "packages/extractors/starlark/**"
  - packages/extractors/openapi/src/script.rs
  - packages/cli/src/artifact/scripted.rs
  - packages/schemas/src/typebox/definition.ts
  - docs/guides/starlark-scripts.md
links:
  - .decisions/0038-starlark-for-bundled-built-ins.md
  - docs/guides/starlark-scripts.md
  - docs/design/proposals/embedded-transform-language.md
---

# A definition names a Starlark script with the built-in it composes

## Decision

A projection whose built-in extractor is composed by a Starlark script names
both: `"extractor": {"builtin": "openapi-spec", "script": "<path>"}`, the path
relative to the definition's project like a custom extractor's program. The
built-in's own inputs are checked as usual, and any other input passes through
untouched to the script's `pipeline(options, inputs)`. The script is one of the
definition's sources, so it's part of the definition digest.

## Why

The proposal's example named only the script, which would leave the CLI to find
the built-in from the script's `load`. Every part of the CLI that treats a
built-in specially (its schema, renderer, timeout, scope, determinism, memory
ceiling, identity version, inputs) would then have to read and parse the script
first. Named in the definition, the built-in is known when the definition loads,
the same way a built-in comparator is named (`{"builtin": ...}`), and a script
that loads another extractor's module fails, naming both.

## Implications

- `builtin` must name an extractor that offers scripts; anything else fails when
  the definition loads, listing those that do.
- A scripted built-in runs as the built-in does: in its own process under its
  memory ceiling and timeout, with its determinism and scope, and its
  extractions cached by the same key plus the script's bytes. Provenance names
  the built-in.
- Like a custom extractor, it runs only with `--trust`. Whether a script may run
  without it is still open (the proposal's decision 5).
- The feature stays experimental
  ([0038](0038-starlark-for-bundled-built-ins.md)).
- The owner answered the rest of the questions this work raised on 2026-12-21.
  Starlark stays experimental and is decided after real use.
  `kubernetes-resources` offers scripts next, then the other configuration
  readers one at a time. The script surface is versioned under the extractor's
  semantic version (`@projections/openapi@0` while experimental). Scripts are
  type-checked statically when they load. Editor support at launch is docs
  only. The context's methods and the limits (an execution budget and a call
  depth) stand as built, to be revisited with use.

## Rejected alternatives

- Only `script`, the built-in found from its `load`: the CLI would read and
  parse the script before it knew what kind of extractor the definition has.
- A new top-level field beside `extractor`: a script is how the extractor is
  composed, so it belongs to the extractor, as a command's `sources` do.
