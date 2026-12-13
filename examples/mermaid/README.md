---
description: A script that draws a comparison's changes as a Mermaid flowchart
---

# Comparisons as Mermaid

[`comparison-to-mermaid.mjs`](comparison-to-mermaid.mjs) reads a saved
comparison of a graph-shaped projection (what `projections compare --json` or
`--output` writes) and prints a Mermaid flowchart of what changed. Copy it into
a repository and adapt it; it needs Node.js 20 or later and no packages.
[Draw a comparison as Mermaid](../../docs/guides/mermaid.md) explains what it
draws, posts its diagram on pull requests and says what it can't show.

```sh
node comparison-to-mermaid.mjs services.comparison.json > changes.mmd
```

The test runs it on
[`test/fixtures/services.comparison.json`](test/fixtures/services.comparison.json),
which the CLI wrote for [the polyglot example](../polyglot/README.md) with
[`services.before.json`](test/fixtures/services.before.json) committed as its
`services.json` and then
[`services.after.json`](test/fixtures/services.after.json):

```sh
projections compare HEAD~1..HEAD -p services-node --trust --output services.comparison.json
```

It checks that the guide shows the script as it is and the diagram it prints.
