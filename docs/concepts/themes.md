# Color modes and themes

Projections uses six words for how it looks, each for one thing only. Every
flag, URL parameter, message, input and API below uses them this way, and none
of them has another name.

| Term                              | What it is                                                 | Shape                                   |
| --------------------------------- | ---------------------------------------------------------- | --------------------------------------- |
| [Color mode](#color-mode)         | Light or dark                                              | `light` or `dark`                       |
| [Theme](#theme)                   | What Projections looks like in both color modes            | a built-in theme's name or a theme seed |
| [Built-in theme](#built-in-theme) | A theme Projections ships, by name                         | `projector`, `github`, `claude`, …      |
| [Theme seed](#theme-seed)         | The JSON that describes a theme                            | `{light?, dark?}`, each a seed mode     |
| [Seed mode](#seed-mode)           | One color mode of a theme seed                             | `{background, text?, …, sans?, mono?}`  |
| [Host theme](#host-theme)         | A theme the app showing Projections supplies while it runs | the app's own variables                 |

A theme resolves, in each color mode, to [theme tokens](#theme-tokens): the
values renderers draw with.

## Color mode

Whether Projections is drawn light or dark: `light` or `dark`, nothing else. A
theme covers both; the color mode picks one of them.

- `--color-mode` on `show` and `compare` (`light`, `dark`, or `light,dark` for
  an image in each) and on `view screenshot` (`light` or `dark`).
- `?color-mode=` in a viewer or `--html` page's URL.
- `colorMode` in the embedding bridge's `theme` message, the renderer protocol's
  `theme`, a screenshot's JSON, and the Action's image indexes.

Unless a person, the app or the link chooses one, the page follows the reader's
system. See [the `--html` page's color mode](../runner/html-pages.md#color-mode)
for the order the sources win in.

## Theme

What Projections looks like in both color modes: its surfaces, text, rules,
accent, focus ring and font families, and the corner radii and the rest of the
[theme tokens](#theme-tokens) Projections derives from them. A theme never
changes the change colors' meaning or their contrast, so it can only ever
recolor a view.

A theme is named by a [built-in theme](#built-in-theme)'s name or given as a
[theme seed](#theme-seed):

- `--theme` on `show`, `compare`, `view` and `view screenshot` (`view` puts it
  in the link it prints).
- `?theme=` in a viewer or `--html` page's URL: a built-in theme's name, or a
  seed's percent-encoded JSON.
- The GitHub Action's `theme` input, for its pull request images (`github` by
  default).

`light` and `dark` aren't themes: `--theme dark` is refused, with a hint to use
`--color-mode dark`. See
[the `--html` page's theme](../runner/html-pages.md#theme) for the order the
sources win in.

## Built-in theme

A theme Projections ships, named so a flag or link can take it:

| Name        | What it matches                               |
| ----------- | --------------------------------------------- |
| `projector` | Projections' own theme, the default           |
| `github`    | GitHub's, as a pull request artifact shows it |
| `claude`    | Claude Code's Preview pane                    |
| `chatgpt`   | the ChatGPT and Codex desktop apps            |
| `t3code`    | T3 Code's in-app browser                      |

No built-in theme is named `light`, `dark` or `system`, which name color modes.
[Built-in themes](../runner/agent-tools.md#built-in-themes) says what each is
matched to.

## Theme seed

The JSON that describes a theme, from which Projections derives every theme
token:

```json
{
  "light": {"background": "#f7f6f3", "text": "#2b2a27", "border": "#e4e2dd", "accent": "#3b6fd4"},
  "dark": {"background": "#1f1e1c", "text": "#ecebe8", "border": "#34322f", "accent": "#7aa2f7"}
}
```

Either mode may be left out: where a seed has no mode, the theme beneath it (the
link's, the page's own or `projector`) shows in that color mode. A seed is taken
inline or from a JSON file by `--theme`, percent-encoded by `?theme=`, and as an
object by the embedding bridge's `theme` message (`seed`).

## Seed mode

One color mode of a theme seed: an object with these keys, and no others.

| Key          | What it sets                                            | Needed |
| ------------ | ------------------------------------------------------- | ------ |
| `background` | the surface the projection sits on                      | yes    |
| `text`       | text                                                    |        |
| `muted`      | secondary text                                          |        |
| `border`     | rules and edges                                         |        |
| `accent`     | selection, links and the accent                         |        |
| `focus`      | the focus ring                                          |        |
| `sans`       | the sans-serif font families, as a CSS font family list |        |
| `mono`       | the monospace font families, likewise                   |        |

`--theme` and `?theme=` take each color as `#rgb`, `#rrggbb`, `#rrggbbaa`,
`rgb()` or `rgba()`. The embedding bridge's `seed` also takes any other
[CSS Color 4](https://www.w3.org/TR/css-color-4/) color, such as `oklch()` or a
named color, which the artifact resolves to sRGB first. Font families are names
the reader already has: Projections loads no fonts. In TypeScript, a seed mode
is host core's `ThemeSeedMode` and a seed its `ThemeSeed`.

## Host theme

A theme the app showing Projections supplies, which Projections maps to theme
tokens. It arrives one of two ways:

- **Live**: the app sends it while the page runs. VS Code's color theme, in the
  extension's webviews, and a framing page's theme, sent over the
  [embedding bridge](../contracts/embedding-bridge.md#theme) as a color mode and
  a theme seed, are live. A live host theme wins over the link's `?theme=` and
  the theme written into the page, since the app knows what surrounds it.
- **Detected**: the page reads it from the document around it. The GitHub
  Copilot app's canvas theme, its variables on the canvas, is detected. A
  detected host theme comes after the link's `?theme=` and the theme written
  into the page, so `?theme=projector` keeps Projections' own theme in the
  canvas.

Where none of these decides a color mode, the page draws it in `projector`.

## Theme tokens

The named values a theme resolves to in one color mode, which the host sends
renderers as `theme {colorMode, version, tokens}` and exposes as
`--projections-<name>` CSS custom properties: surfaces, text, borders, the
change colors, the categorical palette, type, spacing and corner radii. The
[renderer SDK](../guides/renderer-sdk.md#theme-tokens) lists them all. A
renderer reads tokens; it never reads a theme seed or a theme's name.

## Retired words

"Look", "preset" and "palette" alone don't name any of these: a built-in theme
is never a preset, and a theme is never a look or a palette. "Categorical
palette" keeps its meaning, the theme token hues renderers draw categories in.
