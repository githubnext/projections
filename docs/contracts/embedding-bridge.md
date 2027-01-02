# Embedding bridge

A self-contained Projections page (`projections show|compare --html`) can be
framed by another site, for example a code-review page that shows a projection
in a sandboxed, cross-origin iframe. The embedding bridge lets that page put its
comments on the projection's items and theme it, over `postMessage`, without any
access to the frame: it can't read the frame's DOM, and the frame can't read the
page's.

The bridge is generic and small. Any page that frames an artifact can use it,
and it needs no Projections package: the messages below are the whole contract.
The [embedding guide](../guides/embedding.md#commenting-on-a-framed-artifact)
has a copy-paste example, and
[`examples/embedding/embedder.html`](../../examples/embedding/README.md) is a
working page with a comment sidebar.

## Framing an artifact

```html
<iframe sandbox="allow-scripts" src="https://artifacts.example/change.html"></iframe>
```

The bridge works with `sandbox="allow-scripts"` alone, and needs nothing else:
no `allow-same-origin`, no `allow-popups`, no network. The artifact keeps its
own content security policy (`connect-src 'none'`, scripts only by its nonce),
which the bridge doesn't change.

The bridge is **opt-in**. The artifact listens from the moment its script runs,
but sends nothing until the framing page sends `hello`. A page nobody frames
(where `window.parent` is the page itself) doesn't listen at all. Send `hello`
when the frame loads, and again every few hundred milliseconds until `ready`
arrives: where the artifact's script starts after the frame's `load` (a page
inserted into another document, or a slow device), the next `hello` is heard.

## Messages

Every message, in both directions, is one envelope:

```json
{"protocol": "projections-embed", "version": 1, "type": "…", "…": "…"}
```

Each side ignores a message that isn't exactly a known type of the version it
speaks, with only that type's fields, each within its cap. A message is never
partly applied.

### Embedder to artifact

- `hello {capabilities?}` opens the bridge (`capabilities`, a list of strings,
  is for later versions). Once a projection is presented (at once, or as soon as
  it is), the artifact answers `ready` and then reports the selection. A second
  `hello` gets another `ready`, and the selection as it is then.
- `annotations {items [{anchor, count?, state?, label?}]}` draws a marker on
  each anchor's item, replacing any earlier set. `state` is `open`, `resolved`
  or `outdated`, drawn in an attention, done or subtle tone; `count` is a whole
  number; `label` is a short accessible description such as `2 comments`.
  Anchors of another projection, or of no item, are skipped.
- `focus {anchor, id?}` selects the anchor's item in every pane and view, as a
  click would, and answers `anchorStatus` for it.
- `query {anchors, id?}` answers `anchorStatus` for each anchor, with its digest
  when it is present.
- `theme {colorMode, seed?}` shows the artifact in that color mode (`light` or
  `dark`) and, with `seed`, a [theme seed](../concepts/themes.md#theme-seed), in
  that theme (see [theme](#theme)). A seed that isn't one refuses the whole
  message.

Messages other than `hello` are taken only after a `hello`; `focus` and `query`
only once `ready` was sent.

### Artifact to embedder

- `ready {capabilities, projection {id, title}, revisions {before?, after}}`
  comes after `hello`, once a projection is presented. `capabilities` lists
  `selection`, `annotations`, `focus`, `query`, `theme` and `theme-seed` (its
  `theme` takes `seed`). `revisions` are the commits each side was extracted at:
  `after` alone for one revision.
- `selection {anchor, anchors, label, rect}` comes right after `ready`, then
  whenever the selection, or where it is drawn, changes (on scroll and resize
  too, at most once a frame). `anchor` is the item chosen (its `after` side
  unless someone chose a side or a property) and `anchors` every item the row
  stands for; with nothing selected, `anchor`, `label` and `rect` are `null`.
- `anchorStatus {id?, items [{anchor, present, reason?, digest?}]}` answers
  `focus` and `query`, with the request's `id`. `digest` needs the browser's Web
  Crypto, so an artifact served over plain `http` (not a secure context) leaves
  it out.
- `annotationActivate {anchor, anchors}` comes when someone activates a marker
  the embedder asked for; the item is selected first. `anchors` are the
  marker's: one row can carry several.

`label` is plain text, the item's label as the artifact shows it: put it in the
page with `textContent`, never as HTML. `rect` is `{x, y, width, height}` in CSS
px in the iframe's viewport, `null` while the item is out of view; add the
iframe's own `getBoundingClientRect()` to place a popover beside the item.

`reason` says why an anchor isn't present: `projection` (another projection's
anchor), `item` (no such item on that side, for example removed or renamed
since), `side` (a `before` anchor in a single revision), `property` (the item
lacks that property), or `invalid` (not an anchor).

### Anchors

An anchor is an opaque, URL-safe string naming one item of one projection, on
one side of a comparison, and optionally one of its properties. Store it as it
is, beside the comment, with the `digest` a `query` gave for it and the
`revisions` from `ready`; never build or parse one. An anchor of a `before` item
is one only that side has, as a comment on a removed line of a diff is. An item
whose anchor would be longer than the [cap](#caps) (an ID thousands of
characters long) has none: the artifact never sends an anchor it wouldn't take
back.

Later, ask a newer artifact with `query`: an anchor that is no longer `present`,
or whose `digest` differs from the stored one, marks the comment outdated, and
`annotations` can draw it so (`state: 'outdated'`).

## Theme

`theme` takes the embedder's [color mode](../concepts/themes.md#color-mode) and,
optionally, its theme as a [theme seed](../concepts/themes.md#theme-seed) in
`seed`: `light`, `dark` or both, each a
[seed mode](../concepts/themes.md#seed-mode), as `--theme` and `?theme=` take
one.

| Key          | What it sets                                                                   |
| ------------ | ------------------------------------------------------------------------------ |
| `background` | the surface the projection sits on; every seed mode needs one                  |
| `text`       | text                                                                           |
| `muted`      | secondary text                                                                 |
| `border`     | rules and edges                                                                |
| `accent`     | selection, links and the accent                                                |
| `focus`      | the focus ring                                                                 |
| `sans`       | the sans-serif font families, names the reader already has (it loads no fonts) |
| `mono`       | the monospace font families, likewise                                          |

Any other key refuses the message. Each color must be one CSS color in any
[CSS Color 4](https://www.w3.org/TR/css-color-4/) form the reader's browser
supports: `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, `rgb()`/`rgba()`,
`hsl()`/`hsla()`, `hwb()`, `lab()`/`lch()`, `oklab()`/`oklch()`,
`color(<space> …)`, or a named color. Anything else refuses the message: a value
with `var()`, `url()`, `attr()`, `env()`, `calc()` or `currentcolor`, a function
nested in another (`color-mix()`, `light-dark()`), or more than one value. The
artifact resolves each color to sRGB numbers in the browser (painting it and
reading it back, which maps a color outside sRGB, such as a wide-gamut
`oklch()`, into range) and uses only those numbers. `sans` and `mono` are plain
or quoted family names separated by commas.

An artifact that takes `seed` lists `theme-seed` in `ready`. An artifact
published before it refuses a `theme` with `seed`, since it refuses a field it
doesn't know, so send `seed` only to an artifact whose `ready` lists
`theme-seed`; to an earlier one, send the color mode alone.

So a host whose design system writes its colors in `oklch()` sends them as they
are. For example, a page in Orca might send its `--orca-*` variables:

```js
const style = getComputedStyle(document.documentElement)
const read = name => style.getPropertyValue(name).trim()
frame.contentWindow.postMessage(
  {
    protocol: 'projections-embed',
    version: 1,
    type: 'theme',
    colorMode: 'dark',
    seed: {
      dark: {
        background: read('--orca-background'), // oklch(0.145 0 0)
        text: read('--orca-foreground'),
        muted: read('--orca-muted-foreground'),
        border: read('--orca-border'),
        accent: read('--orca-ring'),
        focus: read('--orca-ring'),
        sans: read('--orca-font-sans'),
      },
    },
  },
  '*',
)
```

The artifact derives its whole theme from the seed as it does for `?theme=`,
keeping its change colors and their contrast, so a theme can only ever recolor
it. From the first valid `theme` on, the embedder's color mode replaces the
reader's system preference, which the artifact otherwise follows.

An `--html` page written or linked with a
[theme](../runner/html-pages.md#theme), a built-in theme's name or a seed, keeps
it under the message: a `theme` with a color mode alone shows that mode in that
theme, and one with a seed replaces that theme in each color mode the seed
lists, keeping its font families where the seed gives none.

## Caps

| What                                             | At most                                   |
| ------------------------------------------------ | ----------------------------------------- |
| An anchor                                        | 4096 characters                           |
| Items in one `annotations`                       | 5000                                      |
| An annotation's `count`                          | 1,000,000                                 |
| An annotation's `label`                          | 64 characters                             |
| Anchors in one `query`                           | 1000                                      |
| A request `id`                                   | 64 characters                             |
| `capabilities` in a `hello`, and each one        | 16, of 32 characters                      |
| A value in `seed`                                | 512 characters                            |
| Messages from the embedder per second            | 120 (the rest are dropped)                |
| A `selection`'s `label`                          | 200 characters (longer ones end with `…`) |
| Anchors in a `selection` or `annotationActivate` | 32                                        |

## Security model

The artifact presents a projection someone chose to publish; the embedding page
is a site that frames it. Neither trusts the other, and the bridge is built so
that neither has to.

- **Who the artifact listens to.** Only `window.parent`: a message whose
  `event.source` is anything else (one of the artifact's own renderer frames,
  another window) is dropped before it is read, and so is everything before
  `hello`. The envelope's protocol and version, the type, every field and every
  cap are checked, and unknown types and fields are ignored. Messages past the
  rate cap are dropped.
- **Who the artifact talks to.** Only the page that said `hello`, and only at
  its origin: every message is posted with the `targetOrigin` the `hello` came
  from (its `event.origin`, which the browser sets and the sender can't forge).
  The artifact's own sandboxed origin is opaque, so it can't name the parent's
  origin before that; it learns it from the `hello`. Only an embedder whose own
  origin is opaque (itself sandboxed) is posted to with `'*'`.
- **What crosses.** To the embedder: the projection's ID and title, the commits,
  anchors, digests, a selected item's label and where it is drawn. That is what
  the embedder already shows the person in the frame, nothing of the extraction
  besides. To the artifact: anchors, counts, a state, a short label, a color
  mode and a theme seed. No comment bodies or user identities need to cross, and
  the protocol has no field for them.
- **Nothing runs.** No message carries code, HTML, CSS text, URLs or paths. The
  artifact acts only through its view's own operations: select an item, draw a
  marker (a count and a tone; the label is an accessible name set as text), and
  theme. Colors are resolved to sRGB numbers (parsed, or painted by the browser
  and read back) and written back as colors the theme derives (never as the text
  sent), so `url()`, `var()`, `;` or an arbitrary property can't reach a style
  sheet. A seed's keys select from a fixed list and are never used as property
  names, and its font families are checked as plain lists of names.
- **No weaker artifact.** The bridge adds no permission: the artifact still
  works under `sandbox="allow-scripts"` alone, and its content security policy,
  renderer sandboxes and network refusal are unchanged. The embedder can't read
  the frame, open windows from it or navigate it through the bridge.
- **Who may frame it.** Any page that can frame the artifact can say `hello` and
  read what the bridge offers: the projection's title, its commits, and, through
  `query`, whether items it guesses exist and their digests (a digest of a short
  property value can be guessed by trying values). That is no more than the page
  shows anyone who opens it. An artifact served behind sign-in that must not be
  framed by other sites says so with its server's `frame-ancestors`; the CLI's
  pages are files and set none.
- **What it can't stop.** An embedder decides what the person sees around the
  frame, and can draw markers that mislead (a count that isn't real). That is
  the embedder's own page, as any comment it shows is. A framed page is still
  subject to what any framed page is: the embedder chooses its size and can
  cover it.

The protocol is versioned: a later version adds types or fields under a new
`version`, and an artifact answers only the versions it speaks.
