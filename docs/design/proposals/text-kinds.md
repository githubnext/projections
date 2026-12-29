# Proposal: text that wraps by its kind

Status: **adopted 2026-12-27**. Nothing here is implemented yet. Its decisions
are recorded as [0078](../../../.decisions/0078-text-wraps-by-its-kind.md) (text
wraps by its kind),
[0080](../../../.decisions/0080-text-never-leaves-its-box.md) (text never leaves
its box), [0081](../../../.decisions/0081-key-value-lists-stack-when-narrow.md)
(key-value lists stack where narrow) and
[0082](../../../.decisions/0082-svg-text-measured-by-font-advances.md) (SVG text
is measured with the fonts' own advances).

The kit decides where a line of text may break from the characters in it. A
regular expression breaks at its `|` and `(`, a module name splits at a
camelCase hump while a dot earlier on the line would have held it whole, and an
SVG card sizes its label by counting characters. This proposal replaces that
with one line rule whose breaks depend on the text's **kind** (prose, name,
path, pattern or hash), which the renderer declares from what the value is. The
same rule lays out HTML and SVG text, no text leaves its box at any width, a
key-value list stacks where it is narrow, and SVG text is measured with the
bundled fonts' real glyph widths.

## Settled decisions this touches

- [0046](../../../.decisions/0046-layout-from-meaning.md), layout comes from the
  extraction's meaning: kept, and extended to text. A renderer picks a value's
  kind from what the field is (an OpenAPI `pattern`, a module, a source file),
  never from what its characters look like.
- [0021](../../../.decisions/0021-built-ins-from-public-parts.md), built-ins are
  made from public parts: every piece below (the kinds, the line function, the
  measuring table, `DataText`) is public and typed, so a team's renderer uses
  the same rule a built-in does.
- [0007](../../../.decisions/0007-no-design-system.md), no design system: kept.
  The measuring table is generated from the kit's own vendored fonts.
- [0006](../../../.decisions/0006-browser-safe-packages.md), browser-safe
  packages: kept. The font parser runs only at build time; the kit ships a
  generated table.
- [0008](../../../.decisions/0008-downward-dependencies.md), downward
  dependencies: kept. The table lives with the fonts in the renderer SDK, which
  the kit already depends on.
- [0024](../../../.decisions/0024-constants-in-constants-files.md), constants in
  constants files: the minimum value column (12 characters), the hash's kept
  digits and the sweep's widths are constants.
- [0025](../../../.decisions/0025-change-hues-never-nest.md), containers never
  take a change color: a pattern's syntax, if it is ever tinted (an open
  question), is muted against the text's own ink, never a change hue.
- [0012](../../../.decisions/0012-additive-schemas.md), additive schemas: if
  extractors later declare a kind for a label run, it is a new optional field.

## The problem

Two pull requests found the same root cause from two sides.

- [#1741](https://github.com/githubnext/projections/pull/1741) breaks a long run
  of code in a changed value at its punctuation rather than cutting it. In
  review, a regular expression such as `(?:www|mobile|m)\.` broke into `(?:`,
  `www|`, `mobile|` and `m)\.` lines, which reads as noise: a regex isn't a
  sentence, and its `|` is not a word boundary. In a 140 px card the value sat
  in a sliver beside its key, and the word `mobile` ran out of the card.
- [#1756](https://github.com/githubnext/projections/pull/1756) wraps long module
  names on the architecture view's compact cards.
  `Storefront.Plugin.DiscountRules.CustomerSegments` wraps as
  `Storefront.Plugin.Discount` then `Rules.CustomerSegments`, because a
  camelCase hump is as good a break as a dot. And because a card's width is the
  label's length times one advance (6.6 units for sans), the gap between the
  label and the expander icon after it varies from 17 to 37 px across cards.

Measured on the vendored Projector Sans at 12 px:

| Label                  | Width counted (6.6 × length) | Width drawn | Gap after it   |
| ---------------------- | ---------------------------- | ----------- | -------------- |
| `illicit little lists` | 132 px                       | 78 px       | 60 px          |
| `storefront-actuator`  | 125 px                       | 105 px      | 27 px          |
| `Storefront.Web`       | 92 px                        | 83 px       | 17 px          |
| `MMMM WWWW`            | 59 px                        | 93 px       | −28 px (spill) |

## Today's pieces

| Piece                                                                                       | Surface | What it does                                                                                         |
| ------------------------------------------------------------------------------------------- | ------- | ---------------------------------------------------------------------------------------------------- |
| `textBreaks`, `textSegments`, `wrapText` (`wrap.ts`)                                        | both    | Breaks after `, . _ / - :`, before camelCase humps and argument brackets; tokens move whole first.   |
| `BreakableText` (`breakable.tsx`)                                                           | HTML    | Draws those breaks (`pk-wbr`); cuts a segment of 12 or more characters with an ellipsis.             |
| `runBreaks` ([#1741](https://github.com/githubnext/projections/pull/1741), `run-breaks.ts`) | HTML    | In a changed value, breaks a long segment at its punctuation instead of cutting it.                  |
| `LabelText`                                                                                 | HTML    | A label's runs, each in its declared font; wraps (`BreakableText`) or truncates at its end or start. |
| `LineLimitedText`                                                                           | HTML    | Whole up to N lines, then an ellipsis; measures the DOM.                                             |
| `IdentifierText`                                                                            | HTML    | Fonts only: identifiers in a sentence in mono.                                                       |
| `cardLabelLines`, `wrappedLabelRoom`, `cardLabelWidth`                                      | SVG     | A card's label on up to 3 lines of a balanced block, sized in characters.                            |
| `cutText`, `cutKeepingEnd`, `cutAtBreak`, `cutToken`                                        | both    | Cuts with an ellipsis at the end, keeping the end, at a break, or a hash at 12 digits.               |
| `proseLines`, `labelRoom`, `cardTextWidth`, `runAdvance`                                    | SVG     | Width as characters × one advance per font.                                                          |
| `greedyWrap`, `balancedWrap`                                                                | SVG     | Whole items (chips) onto rows by their widths.                                                       |

## Kinds

A kind says what a value is, and so where it may break. Each kind lists its
break opportunities in order of preference; anywhere is every kind's last
resort.

| Kind      | For                                                         | Breaks, most preferred first                                                                                                                             | Where lines are limited (SVG)    |
| --------- | ----------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------- |
| `prose`   | descriptions, messages, human labels                        | 1. after a space; 2. after a hyphen between letters                                                                                                      | ellipsis at the end              |
| `name`    | identifiers, qualified names, expressions; default for code | 1. after a space; 2. after `. - _ : ,` (not inside `3.11`) and before an argument bracket; 3. before a camelCase hump                                    | keeps the end (`cutKeepingEnd`)  |
| `path`    | file paths, URLs, routes                                    | 1. after a space; 2. after `/ ? & #`; 3. inside a segment as a name breaks: after `. - _ : ,` and before an argument bracket; 4. before a camelCase hump | keeps the end                    |
| `pattern` | regular expressions, globs                                  | 1. after a space; nothing else                                                                                                                           | ellipsis at the end              |
| `hash`    | digests, commits                                            | never                                                                                                                                                    | start and end: `9151dddd1a…5c6d` |

### The line rule

One function lays out every kind, given a width to fill and a way to measure:

1. A line ends at the furthest opportunity of the **most preferred** level that
   fits. A less preferred level is used only when no opportunity of a more
   preferred one fits: inside a piece too long for a line of its own. So
   `Storefront.Plugin.DiscountRules.CustomerSegments` breaks at its dots, and a
   hump splits `OrderFulfillmentServiceImplementation` only because it has no
   dots. This is the token rule (`betweenTokens`) applied at every level.
2. Anywhere is the last level: between graphemes, never starting a line with
   closing punctuation (`, . ; : ) ] }`) or splitting an escape (`\.`), unless
   nothing else fits at all, since containment comes first (0080).
3. A value that needs more than one line, other than prose, is laid out on a
   **balanced block**: the narrowest width that needs no more lines and breaks
   at no less preferred level than the full width does. A pattern then reads
   `(?:www|mo` / `bile|m)\.` rather than a full line and `\.` alone, while
   `OrderService.Api`, which breaks after its dot at full width, never narrows
   to `Order` / `Service.Api`. SVG labels already balance this way
   (`wrappedLabelRoom`).
4. A hash never breaks. It shows whole where it fits, else its start and its end
   around an ellipsis, after any algorithm prefix (`sha256:6c41f2a9e0…7e8f`). A
   hash inside prose, a name or a path keeps the hash rule; a pattern's
   characters are never taken for a hash. A changed hash, cut, keeps where its
   two sides differ (`cutChange`), so two hashes that differ only in their
   middle never read the same.
5. HTML values wrap as far as they need: a changed value is never cut, except a
   hash. Where lines are limited (SVG titles at 3 lines, density cuts), the last
   line of an unchanged value is cut as the table says. A changed value cut at a
   line limit is an excerpt instead, whatever its kind: its lines start where
   its two sides differ (`cutChange`, `changedValueLines`), so the cut never
   hides what changed (0080). Breaking and cutting are the two ways text stays
   in its box (0080); which one applies is the kind's and the place's, and a cut
   always keeps the whole text in its title.

### API

```ts
type TextKind = 'prose' | 'name' | 'path' | 'pattern' | 'hash'

// Where `text` may break, each opportunity with its level (1 is most preferred).
function textKindBreaks(text: string, kind: TextKind): Map<number, number>

// A run of a label and its kind (a `LabelText` run, a label run on a card).
interface KindRun {
  text: string
  kind: TextKind
}

// A piece of a laid-out line: a range of the source text by its offsets, or text a cut
// inserts (an ellipsis), drawn in the font of the run it sits beside (`at`, an offset).
type LinePiece = {start: number; end: number} | {inserted: string; at: number}

// The one line rule: lines at most `room` wide, each a list of pieces, so a caller draws
// each range in its own run's font (a `tspan` per run, as `card-label.tsx` does with
// `labelRunLines` today) and a cut line's ellipsis where it was measured, without cutting
// again. `measure` is given the pieces of a candidate line and returns its width: each
// range in its own run's font, inserted text in the font of the run beside it, kerned
// against its neighbors, so a cut line is measured as it is drawn.
//
// Text of several runs, each its own kind (a label's sans and mono runs), is given as
// `KindRun`s. Its opportunities are worked out on the whole text, the runs joined, each
// position by the kind of the run it falls in, so a separator next to a run boundary is
// seen as it is in one run. A run boundary is not an opportunity of its own: the same name
// split across two runs (`Storefront.Plugin.Discount` + `Rules.CustomerSegments`) breaks
// where it would in one. Every opportunity, the last resort included, is a grapheme
// boundary of the whole text, so a combining mark or a ZWJ emoji that spans two runs stays
// together. A cut keeps each run's own rule: a hash run is cut in its middle, any other
// where the line ends. `kind` applies to text given as a string, and is ignored for runs.
function textKindLines(
  text: string | readonly KindRun[],
  kind: TextKind,
  room: number,
  measure: (line: readonly LinePiece[]) => number,
  options?: {balance?: boolean; lines?: number},
): LinePiece[][]

// HTML data text by its kind: `BreakableText` renamed, every prop kept.
function DataText(props: {
  text: string
  kind?: TextKind
  // The text that follows in the same value, so a break between runs follows the same rule.
  next?: string
  // What stays on the last line (a list's separator), and how many characters it draws,
  // which a hash set whole keeps room for beside it.
  suffix?: ReactNode
  suffixLength?: number
  title?: string
}): ReactNode
```

Components that draw a value take a `textKind` beside their `font`: `Fact`,
`Field`, `Chip`, `ValueChange`, `ValueList` (and each `ValueItem`), `LabelText`
(per run), `Identifier`, and `GraphCanvas` card labels (`labelKind`, per entity
like `labelRuns`). Left out, the kind follows the font: `text` is `prose`,
`code` is `name`, which is today's behavior for code apart from humps coming
after separators. The prop is `textKind`, not `kind`, because `kind` already
means an entity's kind throughout the kit (`KindLine`, `kindLabel`).

A renderer picks the kind from the field it draws, as it picks the font:

| Renderer       | Value                                | Kind      |
| -------------- | ------------------------------------ | --------- |
| api            | an attribute `pattern`               | `pattern` |
| api            | a route's path                       | `path`    |
| architecture   | a module, project or Gradle artifact | `name`    |
| github-actions | `paths` and `branches` filters       | `pattern` |
| github-actions | an `if:` expression                  | `name`    |
| file-packing   | a file's path                        | `path`    |
| any            | an image digest, a commit            | `hash`    |
| any            | a description or message             | `prose`   |

### HTML

HTML has line breaking of its own, which breaks after hyphens and around some
punctuation. `DataText` turns it off and draws the kind's opportunities instead,
so both surfaces follow one rule:

- Wherever the browser would break on its own between two of the kind's
  opportunities (after a hyphen, inside `--` or `://`), the text there is a
  joined unit (`pk-joined`, as today, but an inline box no wider than its line
  rather than `white-space: nowrap`, so it can still take the last resort). The
  kind's opportunities are drawn as breaks (`pk-wbr`), each marked with its
  level.
- Each piece between level-1 opportunities is an inline box that moves to the
  next line whole where it fits, as `pk-token` does today. A piece wider than
  its line is marked long (`useTokenFit`, generalized from today's one level to
  each level in turn), which opens its next level's breaks.
- A `pattern` piece is one box with `line-break: anywhere`, so every grapheme is
  an equal opportunity and a hyphen or a `|` is no better a place to break than
  any other, balanced with `text-wrap: balance`. An escape (`\.`) and a grapheme
  with the closing punctuation after it are each one unit, an inline box, so no
  line splits the escape or starts with the punctuation.
- Anywhere, for every kind, is `overflow-wrap: anywhere` on the text and on each
  unit (a unit is an inline box no wider than its line), which applies only
  where nothing else fits.

The browser lays out; no script computes HTML lines except to mark a piece long.

### SVG and how it measures (0082)

SVG has no line breaking, so the kit computes lines with `textKindLines` and
measures with a generated table instead of counting characters:

- A script reads `projector-sans.woff2` and `projector-mono.woff2` with
  `fontkit` (a build-time dependency of the SDK, through the committed registry)
  and writes each glyph's advance and every kerning pair, in thousandths of an
  em, to a generated module beside the fonts: at every weight the tokens define
  (400, 500, 600 and 700; `.node-kind` draws at 500) and for each feature set
  the kit's SVG text is drawn with. The default table has only the features a
  browser turns on by default (`kern`, `liga`, `calt`, `ccmp`, `locl`, `mark`,
  `mkmk`, `rlig`, with the stylistic sets frozen into the default glyphs).
  `fonts.py` also keeps optional features a browser applies only when CSS asks:
  `tnum` (`tabular-nums`, a card's detail) gets a table of its own, and `case`
  and `pnum`, which no kit SVG text asks for, get none. SVG text that sets one
  without a table fails a check. Substitutions that change a width are in the
  table too: Projector Sans's ligatures (`ff`, `fi`, `fl`, `fy`, `ti`, `tt`) as
  sequences with their ligature glyph's advance and the kerning either side of
  it; Projector Mono's `calt` and `liga` change no width. `tools fix`
  regenerates it; a check fails when it is stale.
- A test compares the table's widths with full shaping (`fontkit`'s layout,
  which the prototype's widths matched to 0.1 px) over a corpus of fixture
  labels and fails past half a pixel; SVG text drawn with a feature the table
  lacks fails a check.
- `textWidth(text, {font, weight, size, numbers})` replaces each ligature
  sequence, longest first, then sums the advances and pairs of the table its
  options select: `numbers` is `'proportional'` (the default) or `'tabular'`,
  matching where the text is drawn with `tabular-nums` (a card's detail,
  `.node-detail`), which has its own table. It is synchronous and the same in
  the browser, a worker, Node tests and the CLI's snapshots, before any font has
  loaded, so PNG baselines and layouts don't depend on timing.
- Characters the bundled fonts don't have (CJK, Thai, emoji: `fonts.py` keeps
  Latin and the punctuation and symbols the product draws) are drawn in the
  system's fallback font, whose widths no table can know. Before a picture is
  laid out, the kit finds the grapheme clusters that hold any of them
  (`Intl.Segmenter`), waits for the fonts that draw them (`document.fonts.load`
  with those clusters), and measures each run of whole clusters on a canvas in
  the SVG text's own font stack. A cluster is measured whole, the characters the
  bundled fonts do have inside it included (the `1` of the keycap `1️⃣`), and
  none of them is counted again from the table. The layout then runs once with
  those widths, so nothing is drawn twice. Where nothing can measure them (Node
  tests, a worker without `OffscreenCanvas`), each takes a fallback width by its
  class: 1.25 em for a wide character (East Asian Wide or Fullwidth, or an emoji
  presented as one), else the font's widest advance. The width test's corpus
  includes such labels (`Deploy 🚀 target`, a CJK name, a Thai word), and the
  drawn-SVG-text check holds them to their cards in the browser.
- Size: Projector Sans has about 5,400 kerning pairs per weight (45 KB, 18 KB
  gzipped); Projector Mono has none (under 1 KB). Pairs could be stored by class
  to shrink it further.
- SVG text is always drawn in Projector Sans and Projector Mono. The kit's SVG
  text styles name the bundled faces themselves rather than the theme's
  `font-family` tokens, so a host that sets its own fonts (the GitHub theme on a
  pull request's Artifacts tab, the Copilot canvas theme) changes HTML text
  only, and the table's widths stay the widths drawn.

In the prototype, compact cards sized this way leave 6 to 8 px between every
label and its expander (6 px is the designed gap; the rest is rounding to an
even width), where the count left 17 to 60 px, or spilled.

Every kit caller that counts characters today, and changes to widths:

- `card-text.ts`: `cardTextWidth`, `cutText`, `proseLines`, `labelRoom`,
  `cardLabelLines`, `wrappedLabelRoom`, `cardLabelWidth`, `cardLabelWrapRoom`,
  `kindText`, `detailText`.
- `label-runs.ts` (`runAdvance`, `labelRunsWidth`, `cutRuns`), `card-width.ts`,
  `card-method.ts`, `card-metrics.ts`, `svg-status.ts`, and the diff card's
  `diff-card/metrics.ts`, `diff-card/label-lines.ts`,
  `diff-card/method-change.ts`, `diff-card/text.ts` (its kind line, notes and
  summaries) and `diff-card/lines.ts` (`kindWidth`).
- Its own estimates and canvas measures: `graph-canvas/edge-label-placement.ts`
  (a pill's width from `edgeLabelMetrics.advance`, or a canvas once the font is
  known) and `react/components.tsx`'s status width (`measuredWidth`, or
  `svgWordAdvance`) move to `textWidth` too, so every SVG width comes from one
  measure.
- `graph-canvas/compact-card.ts`, `graph-canvas/band.ts`,
  `graph-canvas/badges.ts`, and in React `graph-canvas/card-lines.tsx`,
  `card-label.tsx`, `subtitle.tsx`, `cards.tsx`.
- Built-in renderers: dependency-injection (`diff-text.ts`, `diff.tsx`,
  `flow.ts`, `fold-card.ts`, `geometry.ts`, `registration-text.ts`,
  `registrations-card.tsx`, `renderer.tsx`) and file-packing (`view.tsx`,
  `constants.ts`).
- Not the renderer checks' HTML measures: `measure/overflow.ts` reads drawn
  boxes and `measure/text-bounds.ts` drawn ink, so a mismatch between the table
  and the font (a fallback font, a feature the table missed) is caught in HTML.
  They skip SVG (`text-bounds.ts` excludes it, and `overflow.ts` skips non-HTML
  elements and checks horizontal overflow only against the viewport), so the
  measuring change adds a check of drawn SVG text: each label's ink, from
  `getBBox` of its `text` and `tspan`s, inside its card's text room and clear of
  the controls on the card (an expander, a badge, a status), in every graph
  scenario.

`cardTextMetrics.monoAdvance`, `proseAdvance` and `labelAdvance` go away.
Layouts change wherever a label's width changes, so every graph scenario's PNG
baseline is regenerated once, in the pull request that switches.

## Containment (0080)

Today a word shorter than the kit's cut length (12 characters) is drawn whole,
and a flex or grid item's automatic minimum width can hold it wider than its
box, so `mobile` ran out of a 140 px card. The rule: anywhere is every kind's
last resort, so data text uses `overflow-wrap: anywhere` (which, unlike
`break-word`, also stops a long word from setting its box's minimum width), and
so do a key-value list's labels. A kit browser test renders every part that
draws text (cards and their facts, chips, value lists, value changes, prose
diffs) at every width from 60 to 400 px in 5 px steps and fails on any text
outside its part.

With the prototype's CSS, the kit's parts are contained down to 90 px. Below
that, three still spill by up to 12 px and are fixed in the same change:
`ValueChange`'s arrow stem (its indented after-value), joined separator runs
such as `://` (`pk-joined`, `white-space: nowrap`), and `ProseDiff` text. Every
kind laid out by the prototype's line rule is contained at every width.

## Key-value lists stack (0081)

`Fields` already stacks a list whose longest key doesn't fit half its width, or
leaves its values a column narrower than 12 characters. `Facts` gets the same
rule through the same hook, so a 140 px card puts `pattern` on one line and the
regular expression under it, whatever the value's kind.

## Migration

In order, each a pull request of its own:

1. **Containment and stacking** (0080, 0081): the CSS last resort, `Facts`
   stacking, the three remaining spills, and the width-sweep test. The
   `text-breaks` check (`breaksWord` in `measure/text-breaks.ts`, its probe,
   contract and tests) accepts a break inside a word only where the word is
   wider than its whole line, so a necessary last resort passes and an avoidable
   split still fails. No API change.
2. **Measuring** (0082): the generated table, `textWidth`, every caller above
   moved off character counts, SVG text styles pinned to the bundled faces
   (`graph.css`, `edge-labels.css` and the other SVG text rules, off
   `--projections-font-family`), the fallback measurement that layout waits for,
   the drawn-SVG-text check, and graph baselines regenerated.
3. **Kinds** (0078): `textKindBreaks` and `textKindLines` replace `textBreaks`,
   `textSegments` and `wrapText` (kept as `name`-kind wrappers for one minor
   version); `BreakableText` becomes `DataText` (the old name kept as an alias)
   and marks its text with its kind (`data-text-kind`), which the `text-breaks`
   check reads, so a pattern's breaks between letters pass and a name's still
   fail; `textKind` props; the hash rule's cut keeps both ends.
4. **Built-in renderers** declare kinds where the default isn't right (the table
   above).

What becomes of the motivating pull requests:

- [#1741](https://github.com/githubnext/projections/pull/1741): its tests
  (changed values never cut) stay; its punctuation breaks (`runBreaks`, the
  `useInChangedValue` branch of `BreakableText`) are replaced by the `pattern`
  kind and step 1's containment.
- [#1756](https://github.com/githubnext/projections/pull/1756): its boundary
  headings fix is independent and stands. Its compact-card wrapping lands on
  `textKindLines` with the `name` kind and measured widths, which gives
  `Storefront.Plugin.` / `DiscountRules.` / `CustomerSegments`.

## What stays out

- Data tables keep their own column layout; their cells' text gets kinds like
  any value.
- Syntax highlighting of patterns (an open question below).
- Hyphenation, and line breaking for scripts without spaces between words (CJK,
  Thai). Prose follows the table on both surfaces (after a space, then after a
  hyphen between letters), in HTML through `DataText` like every kind. Text in
  those scripts isn't laid out by the kinds: HTML leaves it to the browser's own
  rules, and SVG breaks it only at the last resort.
- Extractor-declared kinds: renderers declare them first. A label run could
  carry one later, as an additive schema field (0012).
- `greedyWrap` and `balancedWrap` place whole items, not text, and only take
  their widths from the new measure.

## Alternatives

- **Characters choose the breaks** (today, and
  [#1741](https://github.com/githubnext/projections/pull/1741)): one rule for
  every value, but `.`, `|` and `-` mean different things in different values.
- **A `Regex` component only**: fixes patterns, leaves names, paths and the
  measuring as they are.
- **Break all code anywhere**: simple, but splits `DiscountRules` and
  `packages/` mid-word where a dot or a slash would do.
- **Canvas measuring at run time**: exact for the drawn font, but not
  deterministic across font loading and unavailable in Node (0082).
- **A container-query breakpoint for key-value lists**: one width can't suit
  both short and long keys (0081).

## Open questions

These came out of rendering the examples, and each is a place where the examples
could reasonably be read two ways.

1. **Where a pattern breaks.** Anywhere puts a break inside a literal word
   (`(?:www|mo` / `bile|m)\.`). The alternative is to break only between a
   pattern's atoms (an escape, a group's opening, a class, a quantifier), so
   `mobile` stays whole and `[A-Z]` and `{1,9}` are never split. It is a parser
   per pattern language (regex, glob), and it is closer to the punctuation
   breaks [#1741](https://github.com/githubnext/projections/pull/1741) was
   criticized for.
2. **Is a glob a pattern or a path?** `**/*.{js,jsx,ts,tsx}` as a pattern breaks
   anywhere; as a path it breaks after its slashes. The examples draw it as a
   pattern.
3. **Is an expression a name?**
   `${{ github.event.pull_request.head.repo.fork == false }}` is drawn as a
   name, breaking at its spaces and dots. A separate `expression` kind would
   differ only once expressions have operators without spaces around them.
4. **Side by side, then wrapping.** At 240 px a pattern sits beside its key and
   wraps onto two lines, though stacked it would fit on one. 0081 reads the
   list's width, not its values, so that it never flips layout between the two
   sides of a comparison. Reading the widest value of either side would stack
   it, at the cost of measuring values.
5. **Tinting a pattern's syntax** (groups, alternation, quantifiers muted
   against literals) helps read a long regex. It needs a parser too, and must
   stay muted inside a change's hue (0025).
