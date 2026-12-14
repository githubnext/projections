# Architecture card facts

The [`architecture`](../builtins/renderers/graph.md#architecture) presentation
of request flows can say on each component's card what a reviewer asks of it,
read from the document's own relationships, so any extraction with them gets the
facts without extra data. Each is a control, off until the definition presets it
in `presentation.rendererOptions` or a reader turns it on, and offered only when
a revision can say it. Each fact is a row of badges under the card's name, led
by its caption:

- **Runs in**: the nearest entry point whose flows run the component, with its
  kind and how many more do (`go jobs.retry`, background loop +6), or, for a
  utility more than 16 entry points run, how many and of how many kinds (424
  entry points of 6 kinds). Entry points are the kinds the reach view lists:
  those `reaches` relationships come from, or those `metadata.reaches` lists.
  The walk follows every relationship up from the component except containment,
  `reaches` and `gated-by`.
- **Reaches**: the outside systems the component reaches within a number of
  calls (**Reach within**, 5 by default, at most 10), nearest first. A `reaches`
  relationship's `data.path`, the functions from its entry point to the one that
  crosses into its `boundary` (as `go-request-flows`' boundary reach writes it),
  credits each card along the path with that boundary's system; a relationship
  to a component outside every boundary that leads nowhere further (a store, an
  outside service) credits the card it comes from. A component that reaches none
  says so (nothing outside within 5 calls). Bound it: in a large service most
  paths join within ten calls, so an unbounded reach names every system.
- **Flags**: the feature flags the component or a caller within a number of
  calls up (**Flags within**, 3 by default) checks, through `gated-by`
  relationships: two by name, then a count.

**Source** puts each component's file and line, from its first source evidence,
under its name (`orders.go:42`). Only components drawn inside a boundary (a
package's functions) have facts; entry points, stores, flags and boundaries
don't. In a comparison each revision's card reads its own revision, so a
component that newly reaches a system shows it as added. Facts the call graph
can't say come from the extraction's data through the other card controls: a
line count through **Size by**, a worded fact through **Labels**.

```json
"presentation": {"rendererOptions": {"source": true, "runsIn": true, "reaches": true, "reachCalls": 5, "flags": true, "sizeBy": "/data/lines"}}
```
