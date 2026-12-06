# HTML pages

Pass `--html FILE` to `show` or `compare` to write one self-contained HTML file
that presents the projection the way the Inspector does without its
surroundings, drawn by its real renderer: hover and select items, switch the
scope between changes and everything, and, for a comparison, switch between the
renderer's modes (animated, side by side, its diff) and scrub or play the
transition where the renderer supports it. The file opens from disk (`file://`)
in a browser with no server and no network, so you can attach it to an issue,
archive it with a build, or send it to someone without Projections. Normal text
(or JSON) output is still printed as usual, and `--html` combines with `--png`
in one run:

```sh
projections show -p files --html files.html
projections compare main...feature -p files --html change.html --png change.png
projections show --from saved.comparison.json --html saved.html
```

`--html` never overwrites an existing file. When it is written, the command
prints `Wrote FILE (SIZE)` to standard error in every output mode, as `--png`
prints `Wrote FILE`. The image options (`--theme`, `--mode`, `--progress`,
`--side`, sizes and frames) apply only to images: the page follows the reader's
light or dark preference and opens in the renderer's default mode, and the
reader chooses the rest.

**What the file holds.** Building the page runs no browser. The CLI computes the
document exactly as `show` or `compare` does and writes it into the page along
with the Inspector's page script and stylesheet, the shared Engine (its Worker
and Wasm modules), and the renderer documents: the built-in renderer the
definition names and the one its schema falls back to (all of them for the
gallery, which shows the others), and the document's custom renderer under the
same [trust rule](../contracts.md#trust) as `--png`. A custom renderer that
differs from the default branch's needs `--trust` (also accepted with `--from`
and `--before-extraction`, where it authorizes only the renderer); without it,
the page draws with the built-in renderer for the schema and the CLI notes it on
stderr. With `--from`, the custom renderer is found as it is for `--png`,
including `--projections DIR`. Custom comparator comparisons are presented as
computed; the page runs no comparator.

The Engine, the renderers and the page script make up most of the file: a few
megabytes even for a small projection, and more for a large document. Past 32 MB
the CLI still writes the file, with a warning that a browser may be slow to open
it.

**Isolation.** The page carries a content security policy that admits only its
own scripts and allows no connections: nothing is fetched, from the network or
from disk. Each renderer runs in a `sandbox="allow-scripts"` frame with an
opaque origin, under the same renderer policy as in the Inspector (no network),
loaded from a Blob document made from the copy in the file. The document is
data; the renderers are code, exactly as `--png` and the Inspector would run
them.
