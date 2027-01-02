# Proposal: text that wraps by its kind

Status: **adopted 2027-01-01**. Nothing here is implemented yet. Its decisions
are recorded as 0235 (text wraps by its declared kind) and 0236 (text is
measured in the font that draws it), in
[`.decisions/`](../../../.decisions/README.md). That no text leaves its box and
that key-value lists stack where narrow are plain requirements, not decisions:
the kit's tests hold them (below).

The kit decides where a line of text may break from the characters in it. A
regular expression breaks at its `|` and `(`, a module name splits at a
camelCase hump while a dot earlier on the line would have held it whole, and an
SVG card sizes its label by counting characters. This proposal replaces that
with one line rule whose breaks depend on the text's **kind** (prose, name,
path, pattern or hash), which the renderer declares from what the value is. The
same rule lays out HTML and SVG text, no text leaves its box at any width, a
key-value list stacks where it is narrow, and text is measured in the font that
draws it rather than by counting characters.

## Settled decisions this touches

- [0219](../../../.decisions/0219-layout-from-meaning.md), layout comes from
  meaning: kept, and extended to text. A renderer picks a value's kind from what
  the field is (an OpenAPI `pattern`, a module, a source file), never from what
  its characters look like.
- [0209](../../../.decisions/0209-built-ins-from-public-parts.md), built-ins are
  made of public parts: every piece below (the kinds, the line function, the
  measure, `DataText`) is public and typed, so a team's renderer uses the same
  rule a built-in does.
- [0223](../../../.decisions/0223-no-design-system.md), no third-party design
  system: kept. The widths table is generated from the kit's own vendored fonts.
- [0221](../../../.decisions/0221-containers-never-take-a-change-color.md), a
  container never takes a change color: a pattern's syntax, if it is ever tinted
  (an open question), is muted against the text's own ink, never a change hue.
- [0212](../../../.decisions/0212-schemas-evolve-additively.md), schemas evolve
  additively: if extractors later declare a kind for a label run, it is a new
  optional field.
- [0224](../../../.decisions/0224-lifecycles-are-state-machines.md), lifecycles
  are state machines: laying a picture out again when its font arrives is a
  lifecycle, built as one.
- An output fits where it is used (in review in
  [#2255](https://github.com/githubnext/projections/pull/2255)): a pull request
  page draws in the viewer's system fonts, so its text is measured in them; an
  export keeps the bundled faces, so its widths are the same everywhere for the
  characters they hold.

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
   nothing else fits at all, since containment comes first.
3. A value that needs more than one line, other than prose, is laid out on a
   **balanced block**: the narrowest width that needs no more lines and breaks
   at no less preferred level than the full width does. A pattern then reads
   `(?:www|mo` / `bile|m)\.` rather than a full line and `\.` alone, while
   `OrderService.Api`, which breaks after its dot at full width, never narrows
   to `Order` / `Service.Api`. SVG labels already balance this way
   (`wrappedLabelRoom`). In HTML, the browser lays lines out, and balances only
   a pattern (`text-wrap: balance` on its one box, below): a name or a path
   there fills each line greedily at its kind's opportunities, so
   `aa.bbb.c.dddd` may read `aa.bbb.c.` / `dddd` in HTML and `aa.bbb.` /
   `c.dddd` on a card. Both break at the same level; only how full the first
   line is differs.
4. A hash never breaks. It shows whole where it fits, else its start and its end
   around an ellipsis, after any algorithm prefix (`sha256:6c41f2a9e0…7e8f`).
   Where even the shortest of those doesn't fit (`sha256:6c4…7e8f` in a 60 px
   card), it drops the prefix (`6c41…7e8f`), then its end (`6c41…`), and at the
   narrowest shows an ellipsis alone; its whole text is its title throughout,
   and the width sweep includes prefixed hashes. A hash inside prose, a name or
   a path keeps the hash rule; a pattern's characters are never taken for a
   hash. A changed hash, cut, keeps where its two sides differ (`cutChange`), so
   two hashes that differ only in their middle never read the same.
5. HTML values wrap as far as they need: a changed value is never cut, except a
   hash. Where lines are limited (SVG titles at 3 lines, density cuts), the last
   line of an unchanged value is cut as the table says. A changed value cut at a
   line limit is an excerpt instead, whatever its kind: its lines start where
   its two sides differ (`cutChange`, `changedValueLines`), so the cut never
   hides what changed. Breaking and cutting are the two ways text stays in its
   box; which one applies is the kind's and the place's, and a cut always keeps
   the whole text in its title.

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

### SVG and how it measures (0236)

SVG has no line breaking, so the kit computes lines with `textKindLines`, and
measures text in the font that draws it instead of counting characters:

- **In a browser**, the measure is the browser's own: a canvas set to the SVG
  text's computed font (`getComputedStyle(text).font`) measures each candidate
  string, kerning, ligatures and font fallback included. A canvas's `font` can't
  express a feature such as `font-variant-numeric: tabular-nums` (a card's
  detail, `.graph-block-caption`), so text styled with one is measured instead
  by a hidden SVG `text` with the same class and style
  (`getComputedTextLength`). Either way, widths are cached by the text's
  computed font, its `font-variant-numeric` and `font-feature-settings`, and the
  string. Whatever font draws the text is what is measured: the bundled faces in
  an export, the viewer's system fonts on a pull request page
  ([#2255](https://github.com/githubnext/projections/pull/2255)), a host theme's
  own family, and the system's fallback font for characters none of them has
  (CJK, Thai, emoji, measured as whole grapheme clusters with `Intl.Segmenter`).
- **Until that font is available**, and wherever nothing can measure (Node
  tests, a worker without `OffscreenCanvas`), text takes the bundled faces'
  widths from a generated table. A font is available when `document.fonts.check`
  passes for the text's font and characters: system fonts are, at once, so a
  pull request page usually lays out once, in its real fonts. A web font still
  loading is not: the picture is laid out with the table's widths, and laid out
  again, once, when `document.fonts` reports it loaded (`loadingdone`). The
  second layout doesn't animate (a font arriving isn't a change in the data),
  and the lifecycle (measuring, waiting for fonts, laid out) is a state machine
  (0224).
- **The table**: a script reads `projector-sans.woff2` and
  `projector-mono.woff2` with `fontkit` (a build-time dependency of the SDK,
  through the committed registry) and writes each glyph's advance and every
  kerning pair, in thousandths of an em, to a generated module beside the fonts,
  at every weight the tokens define (400, 500, 600 and 700), with the features a
  browser turns on by default (`kern`, `liga`, `calt`, `ccmp`, `locl`, `mark`,
  `mkmk`, `rlig`) and a second table with `tnum` for text set `tabular-nums`.
  Width-changing substitutions (Projector Sans's `ff`, `fi`, `fl`, `fy`, `ti`,
  `tt` ligatures) are in it as sequences. Characters the faces lack take a
  fallback width by class (1.25 em wide, else the face's widest advance).
  `tools fix` regenerates it; a check fails when it is stale, and a test
  compares it with full shaping over a corpus of labels, failing past half a
  pixel. Projector Sans has about 5,400 kerning pairs per weight (45 KB, 18 KB
  gzipped); Projector Mono has none.
- `textWidth(text, {font, weight, size, numbers})` is the measure: the browser's
  where the font is available, else the table's. The line rule's `measure`
  callback is built on it. An export (images, documents, snapshots) draws the
  bundled faces, so there the table and the browser agree, and its layout is the
  same on every machine for the characters those faces hold. Characters they
  lack fall back to the machine's own fonts even in an export, whose widths can
  differ between machines; bundling fallback faces for them is left out (below).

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

## Containment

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

## Key-value lists stack

`Fields` already stacks a list whose longest key doesn't fit half its width, or
leaves its values a column narrower than 12 characters. `Facts` gets the same
rule through the same hook, so a 140 px card puts `pattern` on one line and the
regular expression under it, whatever the value's kind. The rule reads the
list's width and keys, never its values, so a list doesn't change layout between
the two sides of a comparison. A kit browser test stacks and unstacks lists of
short and long keys across widths.

## Migration

In order, each a pull request of its own:

1. **Containment and stacking**: the CSS last resort, `Facts` stacking, the
   three remaining spills, and the width-sweep test. The `text-breaks` check
   (`breaksWord` in `measure/text-breaks.ts`, its probe, contract and tests)
   accepts a break inside a word only where the word is wider than its whole
   line, so a necessary last resort passes and an avoidable split still fails.
   No API change.
2. **Measuring** (0236): the generated table, `textWidth`, every caller above
   moved off character counts, the browser measure and the layout again when a
   web font arrives (a state machine with its `explore` test), the
   drawn-SVG-text check, and graph baselines regenerated.
3. **Kinds** (0235): `textKindBreaks` and `textKindLines` replace `textBreaks`,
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
  carry one later, as an additive schema field (0212).
- Bundled fallback faces (CJK, Thai, emoji) for exports: they would make an
  export's layout reproducible for every script, at the cost of megabytes in
  every bundle.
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
- **The bundled faces' table alone, everywhere**: the same layout on every
  machine, but wrong wherever the text is drawn in another font (a pull request
  page's system fonts, a fallback font), which can spill text out of its box.
- **Drawing SVG text only in the bundled faces**: makes the table exact, but a
  picture on a pull request page would no longer fit the page around it
  ([#2255](https://github.com/githubnext/projections/pull/2255)).
- **A container-query breakpoint for key-value lists**: one width can't suit
  both short and long keys.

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
   wraps onto two lines, though stacked it would fit on one. Stacking reads the
   list's width, not its values, so that it never flips layout between the two
   sides of a comparison. Reading the widest value of either side would stack
   it, at the cost of measuring values.
5. **Tinting a pattern's syntax** (groups, alternation, quantifiers muted
   against literals) helps read a long regex. It needs a parser too, and must
   stay muted inside a change's hue (0221).
