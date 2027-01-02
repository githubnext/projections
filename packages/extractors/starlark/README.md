---
description: Starlark scripts that compose a bundled built-in extractor's pipeline (experimental)
---

# Starlark scripts

> **Experimental**
> ([decision 0210](../../../.decisions/0210-conventions-are-code.md)).

`projections-extractor-starlark` is what every built-in extractor that offers
[Starlark scripts](../../../docs/guides/starlark-scripts.md) shares, evaluated
in the CLI with [starlark-rust](https://github.com/facebook/starlark-rust):

- `compose(script, binding, options, inputs)` loads a script with only the
  bundled modules (`@projections/sdk/extractor` and the extractor's own), with
  no files, network, clock, randomness or environment, checks it statically, and
  calls its `pipeline(options, inputs)`. It returns the pipeline's stages in
  order: the built-in's own, by name with their factory's options, and the
  script's, as functions it runs later.
- `stage(name, run, needs = [], gives = [])`, `guarantee(extractor, name)` and a
  pipeline's `before`, `after`, `replace`, `without` and `names`, checked by the
  SDK's own pipeline, so a script's composition fails where a Rust or TypeScript
  one would, at the script's line. What a stage needs is checked once the
  pipeline is complete, against the guarantees the script's stages and the
  built-in's give
  ([decision 0231](../../../.decisions/0231-stage-guarantees.md)).
- `make_stages` makes the extractor's stages from a composition, each told what
  the stages before it gave (`Given`), so a script's stage's window follows the
  guarantees given before it, not the names of the stages that ran. A script's
  stage gives and needs what it declares, each of the built-in's guarantees with
  its check.
- `Runtime` runs a script's stage over the extractor's state, which the
  extractor's context handle reaches through the evaluator, under one execution
  budget (`MAX_TICKS`) and call depth (`MAX_CALL_DEPTH`) for the whole run, and
  collects the warnings its stages report.
- `failure` reports a script's error as the extraction's failure, its first
  diagnostic at the script's line and column with a `script/…` code.

Each extractor owns its module (`Binding`): its stage names and factories,
`defaults`, the guarantees its stages give (`declarations`, and `GUARANTEES` in
the module, with `export_guarantees`), and the context its stages get, whose
methods keep its invariants. `openapi-spec`'s is
[`projections_extractor_openapi::script`](../openapi/src/script.rs).

## Tests

The behavior is tested where it's integrated, through `openapi-spec`:

```sh
cargo test -p projections-extractor-openapi-spec --test script
```

The guarantees family of the SDK conformance suite runs here, each case as a
script's pipeline:

```sh
cargo test -p projections-extractor-starlark --test guarantees
```
