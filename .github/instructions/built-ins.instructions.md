---
applyTo: 'packages/extractors/**,packages/renderers/**,.built-ins.yaml'
---

# Built-ins are decomposable

Every built-in extractor and renderer must be a thin, documented composition of
public, strongly typed utilities, so a team can add its house conventions with a
small typed pass of its own, without forking, vendoring, patching, swapping a
helper binary or setting environment variables
([docs/design/decomposable-built-ins.md](../../docs/design/decomposable-built-ins.md)).
When you review a change to a built-in, flag:

- A new built-in that isn't declared under `decomposed` in `.built-ins.yaml`, or
  any entry added to `pending` there. That list only shrinks.
- Logic that shapes the extraction or view added to the built-in's entry (its
  crate's `src/lib.rs`, its program's `main`, or a renderer's `main.tsx`) rather
  than to its public library as a utility or a named pass.
- An entry that imports private internals: another first-party crate or package,
  an `internal` Go package, or a module beside it that the library doesn't
  export.
- A new declarative input that adds behavior without building a pass an
  extension could write or replace itself. Inputs are only sugar over passes.
- A new extension mechanism outside the library: a helper swap, an environment
  variable, or code loaded by path.
- Missing pieces of a decomposed built-in: an extension conformance test that
  composes a convention on top of the default composition through the library,
  and an `## Extending` section in its README.
- A refactor of a built-in that changes its extraction without a changelog entry
  that explains each difference.
