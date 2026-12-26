# Draw data-driven colors, fonts and images

Some projections draw things whose look is the data itself: a design system's
color tokens, a font the repository ships, a logo, a heat map. The theme can't
draw those, so they need three things together. This guide builds on
[develop a renderer](develop-a-renderer.md).

## Carry the bytes in the extraction

A renderer has no network and no files: its frame's
[Content Security Policy](host.md#renderer-frames) allows images and fonts only
from `data:` and `blob:` URLs and blocks every request (`connect-src 'none'`).
The extractor reads the files from the revision and puts what the renderer draws
in each entity's `data`: a color as its value, an image as a `data:` URL, a font
as its bytes in base64. Name a font's family after a hash of its bytes, so a
comparison can draw the old and new font side by side. Keep embedded files
small: an extractor's output is capped at 64 MiB by default (see
[Extractors](../contracts/extractors.md)), and a pull request's Artifacts page
that carries the renderer is limited to 16 MiB.

```js
const bytes = readFileSync(join(request.root, "brand/font.woff2"));
const hash = createHash("sha256").update(bytes).digest("hex").slice(0, 12);
entities["font:brand"] = {
  kind: "font",
  label: "brand",
  data: { family: `brand-${hash}`, base64: bytes.toString("base64") },
  evidence: [{ kind: "file", source: "brand/font.woff2" }],
};
```

## Mark the subtree off the design system

Wrap only the part drawn from the data in
`data-projections-off-system="<reason>"`, and keep everything around it (cards,
labels, spacing) on the kit's components. The checks of the design system's look
skip the subtree and list your reason; the behavior checks still apply inside
it, so give images alt text and keep the subtree's size stable.
[Subtrees off the design system](../../packages/renderers/testing/off-system.md)
lists which check is which.

## Draw each kind the way the frame allows

- **Colors** — paint the value directly, inside the marked subtree:

  ```tsx
  <div data-projections-off-system="color samples from the repository's tokens">
    <svg width="64" height="32" role="img" aria-label={`${name}: ${hex}`}>
      <rect width="64" height="32" rx="4" fill={hex} />
    </svg>
  </div>
  ```

- **Fonts** — register them with the `FontFace` API from their bytes, as the
  Inspector does (see the [host UI guide](host-ui.md)): Chrome on a machine with
  no fonts installed fails a data-URL `@font-face` declared in a linked
  stylesheet. Reserve the specimen's box so loading the font doesn't move
  anything:

  ```tsx
  function useFontFace(family: string, base64: string) {
    const [loaded, setLoaded] = useState(false);
    useEffect(() => {
      const bytes = Uint8Array.from(atob(base64), (char) => char.charCodeAt(0));
      const face = new FontFace(family, bytes);
      document.fonts.add(face);
      let live = true;
      face.load().then(
        () => live && setLoaded(true),
        () => live && setLoaded(false),
      );
      return () => {
        live = false;
        document.fonts.delete(face);
      };
    }, [family, base64]);
    return loaded;
  }
  ```

- **Images** — use an `<img>` with the `data:` URL. Prefer it to inlining SVG
  markup from the repository, since an `<img>` never runs the SVG's scripts:

  ```tsx
  <div data-projections-off-system="logo from the repository">
    <img src={src} alt={label} width={96} height={32} style={{ objectFit: "contain" }} />
  </div>
  ```
