---
id: '0078'
title: 'Text wraps by its kind (prose, name, path, pattern, hash), never by the characters in it'
status: accepted
date: 2026-12-27
kind: decision
supersedes: []
superseded_by: []
keywords:
  - text kind
  - text kinds
  - textKind
  - wrap
  - wrapping
  - line break
  - line breaking
  - break opportunity
  - break opportunities
  - wrap before cut
  - wrap-before-cut
  - truncate
  - ellipsis
  - regex
  - regular expression
  - pattern
  - glob
  - qualified name
  - dotted name
  - module name
  - camelCase
  - camel case
  - humps
  - path
  - URL
  - hash
  - digest
  - commit
  - BreakableText
  - DataText
  - wrapText
  - textBreaks
  - cardLabelLines
  - runBreaks
paths:
  - packages/renderers/kit/src/wrap.ts
  - packages/renderers/kit/src/card-text.ts
  - packages/renderers/kit/src/hash.ts
  - packages/renderers/kit/src/react/breakable.tsx
  - packages/renderers/kit/src/react/label-text.tsx
  - packages/renderers/kit/styles/text.css
  - docs/guides/renderer-kit-type.md
links:
  - docs/design/proposals/text-kinds.md
  - docs/guides/renderer-kit-type.md
  - https://github.com/githubnext/projections/pull/1741
  - https://github.com/githubnext/projections/pull/1756
---

# Text wraps by its kind (prose, name, path, pattern, hash), never by the characters in it

## Decision

Where a line of text may break is chosen by the text's kind, which the renderer
declares from what the value is, not from the characters in it. The kit has one
line rule with five kinds, shared by HTML and SVG:

- `prose`: words. Breaks between words.
- `name`: identifiers, qualified names and other code (the default for code).
  Breaks between words, then after `.` `-` `_` `:` `,` and before a bracket that
  opens arguments, and before a camelCase hump only inside a segment too long
  for a line of its own.
- `path`: file paths, URLs and routes. Breaks after `/` `?` `&` `#`, then inside
  a segment as a name does.
- `pattern`: regular expressions and globs. No punctuation breaks: whole where
  it fits, between words if it has spaces, and otherwise anywhere, on a balanced
  block.
- `hash`: an opaque digest or commit. Never breaks; where it doesn't fit, its
  start and its end around an ellipsis.

A line breaks at the most preferred opportunity that leaves it something to
hold, and at a less preferred one only inside a piece the preferred ones can't
fit on a line of its own. Anywhere is every kind's last resort, so no text
leaves its box (0080). A hash inside prose, a name or a path keeps the hash
rule; a pattern's characters are never taken for a hash.

## Why

The kit breaks every piece of code text at the same characters, so a regular
expression breaks at its `|` and `(` as if they were word boundaries
([#1741](https://github.com/githubnext/projections/pull/1741)), which reads as
noise, and a module name splits at a camelCase hump (`Discount` then `Rules`)
while a dot earlier on the line would have held it whole
([#1756](https://github.com/githubnext/projections/pull/1756)). The characters
can't tell these apart: `.` separates a namespace, matches any character in a
pattern and is part of a version. The renderer knows which field it draws (an
OpenAPI `pattern`, a module, a source file), so it declares the kind, as it
already declares the font (`font="code"`), and the kit keeps its rule of never
guessing from what text looks like.

## Implications

- Kit components that draw a value take a `textKind` beside `font`: `Fact`,
  `Field`, `Chip`, `ValueChange`, `ValueList` and its items, `LabelText` runs
  and graph card labels. Left out, it follows the font: `text` is `prose` and
  `code` is `name`.
- `BreakableText` becomes `DataText` with a `kind`. Its HTML and the SVG card
  layout (`cardLabelLines`, `wrapText`) read the same break opportunities, with
  their preference, from one function (`textKindBreaks`).
- The changed-value run breaks of
  [#1741](https://github.com/githubnext/projections/pull/1741) (`runBreaks`) are
  not needed: a changed value is never cut in HTML, except a hash, which is cut
  keeping where its two sides differ (0080), and a pattern breaks anywhere.
- The hash rule's cut keeps the hash's end as well as its start.
- The [design](../docs/design/proposals/text-kinds.md) lists every piece this
  replaces, and what stays as it is.

## Rejected alternatives

- Choosing breaks from the characters (the kit's earlier rule, and
  [#1741](https://github.com/githubnext/projections/pull/1741)'s punctuation
  breaks): `.` and `|` mean different things in different values, and a rule
  that reads them alike breaks some of them badly.
- A regex component with its own wrapping only: it fixes one kind and leaves
  module names, paths and every other value on the old rule.
- Breaking anywhere for all code (`overflow-wrap: anywhere`): it splits
  `DiscountRules` and `packages/` mid-word where a dot or a slash would do.
