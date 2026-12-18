# Comment on a framed projection

[`embedder.html`](embedder.html) is a page like a code-review page that shows a
projection in a sandboxed, cross-origin iframe, with a comment sidebar wired to
the [embedding bridge](../../docs/contracts/embedding-bridge.md). It uses no
Projections package: everything it does is that `postMessage` protocol, so it is
also a reference for adding the same to your own page.

It frames the artifact with `sandbox="allow-scripts"` alone, then:

- says `hello` until the artifact answers `ready`, and sends its theme (the
  picker in the header: light, dark, and two custom palettes as Primer-style
  tokens);
- follows the `selection`, showing the item's label in the sidebar and a small
  popover beside it in the frame;
- adds a comment on the selected item's anchor, asks for its digest (`query`)
  and stores both (in `localStorage`, by projection, where a real page would use
  its server);
- draws each anchor's comment count as a marker (`annotations`): open, resolved
  or outdated;
- shows a comment's item when you click it (`focus`), and scrolls to its thread
  when someone activates a marker (`annotationActivate`);
- on load, checks every stored anchor (`query`) and marks a comment outdated
  when its item is gone or its digest changed.

The Messages panel logs every message in both directions.

## Try it

Write an artifact beside it, from the
[saved comparison example](../saved-comparison/README.md)'s two extractions,
with the CLI on `PATH`:

```sh
projections compare --before-extraction ../saved-comparison/before.json \
  --after-extraction ../saved-comparison/after.json --html artifact.html
```

Then open `embedder.html` in a browser. It frames `artifact.html` from beside
it; `?artifact=<url>` frames another one, and the header's file picker loads any
artifact file into the frame. From `file://`, every page is its own origin, so
the frame is cross-origin to the page, as it is on a real site; a static file
server (`npx serve`, `python3 -m http.server`) works the same.

`artifact.html` holds the viewer, the engine and the renderers, so it is several
megabytes; it isn't committed here.
