---
id: '0122'
title: 'Theming has one word for each concept, and nothing in it is kept under a former name'
status: accepted
date: 2026-12-30
kind: decision
supersedes: ['0079']
superseded_by: []
keywords:
  - theme
  - themes
  - theming
  - color mode
  - colour mode
  - colorMode
  - light
  - dark
  - light,dark
  - dark mode
  - light mode
  - "--theme"
  - "--color-mode"
  - "?theme="
  - "?color-mode="
  - theme seed
  - seed
  - preset
  - presets
  - built-in theme
  - built-in seed
  - look
  - GitHub's look
  - github look
  - projector
  - Projector theme
  - claude
  - chatgpt
  - t3code
  - host theme
  - app theme
  - VS Code color theme
  - Copilot app theme
  - embedding bridge theme
  - theme tokens
  - token overrides
  - palette
  - category palette
  - change colors
  - change colours
  - kind color
  - skin
  - appearance
  - style
  - high contrast
  - density
  - matte
  - seed mode
  - theme-seed
  - ThemeSeedMode
  - EmbeddingSeed
  - cli/screenshot v1
  - screenshot colorMode
  - theme input
  - deprecated alias
  - former name
  - "theme-colors"
  - tokens
paths:
  - packages/cli/src/commands/image.rs
  - packages/cli/src/commands/image/**
  - packages/cli/src/commands/view.rs
  - packages/cli/src/view/theme.rs
  - packages/cli/src/snapshot.rs
  - packages/cli/src/snapshot/settings.rs
  - packages/cli/src/tools/screenshot.rs
  - packages/cli/src/service/sweeps.rs
  - packages/schemas/src/typebox/cli-viewer.ts
  - packages/host/core/src/theme.ts
  - packages/host/core/src/theme-seed.ts
  - packages/host/core/src/app-theme.ts
  - packages/host/core/src/github-theme.ts
  - packages/host/core/src/embedding/**
  - packages/host/inspector/src/shell/theme.ts
  - packages/host/inspector/src/viewer/theme.ts
  - packages/host/inspector/src/export/**
  - packages/host/inspector/src/snapshot/settings.ts
  - packages/integrations/github-action/src/lib.mjs
  - packages/integrations/vscode/package.json
  - packages/integrations/copilot-canvas/extension.mjs
  - docs/contracts/embedding-bridge.md
  - docs/runner/agent-tools.md
  - docs/runner/commands.md
  - compare/action.yml
  - packages/integrations/github-action/src/theme.mjs
  - packages/schemas/schemas/cli/screenshot/**
  - docs/concepts/themes.md
links:
  - docs/concepts/themes.md
  - docs/design/proposals/color-mode-and-theme.md
  - .decisions/0012-additive-schemas.md
  - .decisions/0048-deprecation-optional-before-1-0.md
  - "https://github.com/githubnext/projections/issues/2057"
  - "https://github.com/githubnext/projections/pull/2086"
  - "https://github.com/githubnext/projections/pull/2089"
---

# Theming has one word for each concept, and nothing in it is kept under a former name

## Decision

Every flag, URL parameter, protocol field, file, API and doc uses these words,
each for one concept only, and each concept has only this name:

- A **color mode** is `light` or `dark`. `--color-mode`, the URL's
  `?color-mode=` and the `colorMode` field set it.
- A **theme** is what Projections looks like in both color modes: its colors,
  font families and corner radii, which it resolves to **theme tokens** for
  renderers. `--theme`, the URL's `?theme=` and the Action's `theme` input take
  one, as a built-in theme's name or a theme seed.
- A **built-in theme** is a theme Projections ships, by name: `projector`
  (Projections' own, the default), `github`, `claude`, `chatgpt` and `t3code`.
- A **theme seed** is the JSON that describes a theme, `{light, dark}`, either
  mode optional, from which Projections derives the rest.
- A **seed mode** is one color mode of a theme seed: its colors (`background`,
  `text`, `muted`, `border`, `accent`, `focus`) and font families (`sans`,
  `mono`).
- A **host theme** is a theme the host supplies while it runs: VS Code's color
  theme, the Copilot app's, or a framing page's over the embedding bridge.

"Look", "preset" and "palette" alone are retired. A theming name or field that
stops being right is renamed or removed outright, never kept as a deprecated
alias.

[Color modes and themes](../docs/concepts/themes.md) defines each term, its
shape and where it appears.

## Why

[0079](0079-color-mode-and-theme.md) settled these words, but kept their former
uses for a while: `--theme light|dark` as a deprecated alias of `--color-mode`,
the embedding bridge's `tokens` beside its new `colors`, and a screenshot's
`theme` field holding its color mode. Few people rely on these surfaces yet, so
each old name kept now is one more meaning readers must learn later. The
bridge's `colors` also held a seed mode, fonts included, under a name that said
colors alone.

## Implications

- `--theme` takes only a theme. `--theme light|dark|light,dark` is an error, not
  an alias of `--color-mode`, and the CLI service's thumbnail takes only
  `color-mode=`.
- The embedding bridge's `theme` message carries `colorMode` and an optional
  `seed`, a theme seed, which an artifact announces with the `theme-seed`
  capability. Its `tokens` field (GitHub design token names) and the
  `theme-colors` capability are removed: an embedder sends `seed`.
- `projections.screenshot` is version 1 of its schema, with `colorMode` and no
  `theme` holding a color mode, as [0012](0012-additive-schemas.md) asks of a
  removed field.
- The Action's pull request images are drawn in the built-in theme `github` by
  default, and its `theme` input names another. Its files and indexes name each
  image's color mode `colorMode`.
- The Action and the Copilot canvas still fall back to `--theme light,dark` when
  a CLI from before `--color-mode` refuses it: that keeps a workflow that pins
  an older CLI drawing, and is no alias of ours.
- The renderer protocol doesn't change: `RendererEnvironment.theme` is the theme
  resolved in one color mode.
- Precedence is 0079's: a theme resolves per color mode from a live host theme,
  the link's `?theme=`, the theme written into a file, a detected host theme,
  then `projector`; a color mode from the reader's explicit choice, a live host,
  the link, the file, a detected host, then the reader's system.

## Rejected alternatives

- Keeping each former name for one minor version, as 0079 did and
  [0048](0048-deprecation-optional-before-1-0.md) allows before 1.0: it keeps
  two meanings of `theme` alive for a release in exchange for sparing very few
  users one change.
- `colors` and a separate `fonts` field on the bridge: two shapes that are
  almost a seed mode, and one mode at a time, where a seed is the shape every
  other surface takes.
- Splitting the bridge's `theme` message into a `colorMode` message and a
  `theme` message: purer, but an embedder changes both together, and two
  messages can show a frame with one changed and not the other.
