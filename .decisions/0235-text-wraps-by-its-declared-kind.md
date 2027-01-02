---
id: '0235'
title: Text wraps by its declared kind
status: accepted
date: 2027-01-01
supersedes: []
superseded_by: []
keywords:
  - 'wrap'
  - 'wrapping'
  - 'line break'
  - 'break opportunity'
  - 'text kind'
  - 'textKind'
  - 'prose'
  - 'name'
  - 'path'
  - 'pattern'
  - 'hash'
  - 'regex'
  - 'regular expression'
  - 'glob'
  - 'camelCase'
  - 'hump'
  - 'punctuation'
  - 'BreakableText'
  - 'DataText'
  - 'wrapText'
  - 'textBreaks'
  - 'cardLabelLines'
  - 'runBreaks'
paths:
  - 'packages/renderers/kit/src/wrap.ts'
  - 'packages/renderers/kit/src/card-text.ts'
  - 'packages/renderers/kit/src/react/breakable.tsx'
links:
  - 'docs/design/proposals/text-kinds.md'
  - 'https://github.com/githubnext/projections/pull/1868'
---

# Text wraps by its declared kind

## Decision

Where a line of text may break depends on the kind its renderer declares for it
(prose, name, path, pattern or hash), never on the characters in it, and HTML
and SVG follow the same rule. A line breaks at its kind's most preferred
opportunity that fits, and anywhere only when nothing else does.

## Why

One character means different things in different values: `.` separates a
namespace, matches any character in a regular expression and sits inside a
version. Breaking every value at its punctuation split regular expressions at
`|` and module names at camelCase humps. The renderer knows which field it
draws, as it knows the field's font.

## Implications

A regular expression or a glob is a `pattern`, with no punctuation breaks. The
kinds and their opportunities are in the design.
