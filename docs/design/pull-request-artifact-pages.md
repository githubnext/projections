# Pull request artifact pages

Status: **decided**, 2026-12-18.

A pull request artifact page (`--pr-artifact`, published to a pull request's
Artifacts tab; see [Pull request artifacts](../setup/pull-request-artifacts.md))
presents one comparison: the one the pull request's compare job made. This
record says where that comparison is made, with which comparator, and what the
page says about it.

## Decision

**A pull request artifact page carries the comparison CI made, with the
projection's own comparator. Every other surface compares in the browser where
it can. No surface ever substitutes a comparator for the one the definition
declares.**

- **Why the artifact page is the exception.** Comparing in the browser lets a
  surface compare any two revisions a reader picks while it runs: the Inspector,
  the viewer, the VS Code extension and an `--html` page all do. Given a saved
  comparison, they compare its extractions again with its comparator, except
  where they can't: a custom comparator whose file they weren't given, or
  another version's default comparator. That one they present as saved, checked
  against both extractions, as an artifact page does. A pull request artifact
  always compares the same two extractions, the pull request's base and head, so
  comparing them again in every reader's browser only costs size and time.
  GitHub's preview frame also allows no WebAssembly or Workers, so a comparator
  would run there only as slow JavaScript, and a page that held one would be
  larger, further over GitHub's 1 MiB limit for an artifact.
- **The projection's own comparator, always.** The compare job runs the
  comparator the definition declares: the default comparator with its options, a
  built-in comparator, or a custom comparator file, which reaches the job in the
  base branch's push run's artifact (see
  [renderers from source](renderers-from-source.md)). The page never runs
  another one, and holds none: neither a comparator nor any comparator's digest.
- **The page checks what it presents.** It loads the comparison as saved
  (`loadArtifact`'s `comparisons: 'saved'`): the engine checks its changes
  against both extractions, so it can't hide or invent a change, and the page
  refuses a comparison that names another comparator than the definition
  declares. The CLI that writes the page checks the same when it reads a saved
  comparison (`show --from`). The one comparator besides the definition's that
  either accepts is a comparator file someone named explicitly in place of a
  definition's default comparator (`compare --comparator FILE`), which the
  comparison records by its file name, with a notice saying so. The compare job
  never does that: it gives `compare` a comparator file only when the definition
  names one, and then only that file, as the base commit has it.
- **The page says so.** About this projection names the comparator the
  comparison records and says the comparison was made when the page was, then
  checked in the page against both extractions. It never says it compared in
  this browser. Other surfaces keep their wording, which names the comparator
  and says it compared in the browser; for the saved comparisons above that they
  can't compare again, that wording is still to be qualified.

## What the page can't check

A comparison records its comparator's ID and digest. The page checks the ID
against the definition, which both extractions carry, and the changes against
both extractions. It can't check a custom comparator's digest, because that
needs the comparator file and the rules interpreter, which the page doesn't
hold; neither does `show --from`, which writes the page from the saved
comparison without the file. The compare job, which ran the file, is where the
digest is checked. A page whose comparison names the right comparator but was
altered by hand still can't show a change the extractions don't have, or hide
one they do.

## Size

GitHub takes an artifact of up to 1 MiB (1,048,576 bytes, measured on December
31, 2026; it took 16 MiB until December 30), and shows a page only once it has
all of it: a 10 MB page took two to three minutes to appear. The pages measured
below are over the new limit, so the artifact command leaves them out and the
comment says why. So the page carries only what its view needs, and as little of
it as it can. Measured on typical pages, each one comparison drawn by one
built-in renderer:

| Part                        | Graph (before → after)  | Database (before → after) |
| --------------------------- | ----------------------- | ------------------------- |
| Page script                 | 1,774 KB → 723 KB       | 1,774 KB → 723 KB         |
| Viewer stylesheet           | 120 KB → 25 KB          | 120 KB → 25 KB            |
| Two stills (light and dark) | 660 KB → 252 KB         | 423 KB → 174 KB           |
| Engine (JavaScript)         | 574 KB                  | 574 KB                    |
| Renderer                    | 1,178 KB                | 379 KB                    |
| Notices                     | 145 KB                  | 145 KB                    |
| Document and the rest       | 38 KB                   | 19 KB                     |
| **Page**                    | **4,489 KB → 2,934 KB** | **3,435 KB → 2,041 KB**   |

- **The page script and stylesheet are gzipped**, like everything else the page
  carries, in base64. A small inline boot script inflates them
  (`DecompressionStream`), adds the stylesheet and runs the script as an inline
  module, which GitHub's policy allows (`script-src 'unsafe-inline'`). The image
  `onload` loader still starts the boot script where GitHub's preview inserts
  the page as `innerHTML`, where scripts never run on their own.
- **The stills are palette PNGs.** A still is the view's flat fills, strokes and
  text, so its thousands of colours are mostly antialiased edges between a few.
  The CLI keeps the 64 most common colours exactly and draws the rest from a
  256-colour palette made by median cut. About 98% of pixels are unchanged, the
  rest move a few levels along edges, and the still fades into the live drawing
  as before. Lossy WebP was smaller still but lost the stage's faint dot grid. A
  good lossless WebP encoder would match the palette, but the browser's own
  lossless WebP was larger than its PNG.
- **The engine stays.** Checking the saved comparison needs it: it parses and
  normalizes both extractions, checks their digests and definition, checks the
  comparison's changes against them, and derives the attribution and the review
  the view shows. Compiling it with `-Oz` rather than `-O2` saves about 20 KB
  gzipped (5%), too little to trade for an engine optimized for size rather than
  speed on the page, so it doesn't.
- **The viewer and its renderer share the bundled fonts.** The page script and
  every built-in renderer document hold the same two fonts, about 127 KB as
  `data:` URLs. The CLI writes each renderer document with the fonts the page
  script holds named by a placeholder (`projections-font:<length>`), and the
  page puts its own copy back before a frame loads the document, so the frame
  gets the same document, sandbox and policy as before. That takes about 130 KB
  off every page: graph 2,935 KB → 2,803 KB, database 2,042 KB → 1,910 KB. The
  rest they share, mostly a React runtime, is about 45 KB compressed (2% of a
  page); sharing it would mean building the built-in renderers without it, so it
  stays. A custom renderer built with the renderer SDK holds the same fonts, so
  its document shares them too (another 130 KB off a page that carries one),
  unless its own text already reads as a placeholder; the CLI marks a custom
  document it shared (`customFontsShared`), and the page puts fonts back only in
  that one. A font a custom renderer bundles that differs from the page script's
  stays.
- **A budget.** `html-export.spec.ts` fails when a typical page (a graph
  renderer comparison with its stills) passes 3.0 MB.
