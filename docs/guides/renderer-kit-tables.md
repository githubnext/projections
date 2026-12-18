# Renderer kit: tables

When your entities share comparable properties, reach for `DataTable` instead of
hand-rolling table markup—it handles sorting, diffing, folding, and theme checks
out of the box:

```tsx
import {tableSortControls, type Entity} from '@githubnext/projections-sdk/kit'
import {DataTable, useTableProps} from '@githubnext/projections-sdk/kit/react'
import type {DataTableColumn, RendererProps, ViewOptions} from '@githubnext/projections-sdk/kit/react'

const columns: DataTableColumn<Entity>[] = [
  {id: 'name', label: 'Service', value: entity => entity.label ?? entity.id, font: 'code'},
  {id: 'replicas', label: 'Replicas', value: entity => entity.data?.replicas as number, sort: 'number'},
]
export const options: ViewOptions = {
  controls: tableSortControls({columns, default: {column: 'replicas', direction: 'descending'}}),
}
export function View(props: RendererProps) {
  return <DataTable {...useTableProps(props)} label="Services" columns={columns} rows={props.model.entities} />
}
```

- **Columns** — `value(item)` extracts the sortable value for one version of a
  row and formats it for display (using the host's locale for numbers) unless
  `render(item)` overrides it. Set `font: 'code'` for identifiers while keeping
  column headings in the UI font. `align` defaults to `end` for numeric columns,
  and `width` defaults to `fill` for the first column and `fit` for the rest. A
  `fit` column of words or code narrows to its longest word before the table
  scrolls; figures never wrap. A cell counts as changed when `value` differs
  between revisions or when `changed(before, after)` returns true.
- **Column layout** — Peer columns (one per environment, one per platform) take
  `width: 'equal'` to share one width, each as wide as the widest one's content
  whatever their headings say, and take the width the table has to spare between
  them; the other `fill` columns then fit their content. Where the frame is too
  narrow for them, they stay one width and the table scrolls sideways. A table
  has one set of them. `align: 'center'` centres a column's cells and heading,
  for short marks read down the column. `tint: true` sets a column apart with a
  quiet tint of the header band over each row's own surface (more of it in a
  dark theme, whose band is closer to its rows), so it reads as one band down
  the table with the stripes still showing through; a row in a change's hue
  (added, removed, renamed) takes no tint, so hues never stack, while a row
  neutral around its changed cells keeps it. It is edged by a hairline on both
  sides, its heading included, quieter than a divider, so the band never looks
  accidental. `divider: true` draws a line at a column's leading edge in the
  frame's edge color, twice the rules' weight, in every row and its heading.
  Where lines cross, the one that stands out more is drawn on top: a column's
  hairlines and divider run unbroken over the quieter rules between rows, while
  the heading's rule, the frame's edges and a changed row's hued lines are drawn
  over them. The first column's leading edge is the frame's.
- **Rows** — Pass `model.entities` or any compatible `TableRow` list (`id`,
  `before`, `after`, `status`). Each row is a ring unit with `data-entity-id`,
  and its first cell serves as the select button. `tone(item)` gives a row a
  [tone](renderer-kit-components.md#tones) from the version it shows. A row that
  stands for more than one entity or relationship (one whose cells are
  relationships, say) lists the other IDs in its `aliases`, its
  `data-entity-aliases`: the host's hover, selection and filter of an alias find
  the row, the renderer checks count each alias as drawn by it, and the Changes
  scope keeps the row when it shows any of its IDs.
- **Sorting** — Every sortable column header is a button (with `aria-sort` on
  the active column) that toggles sort direction. Configure sorting with
  `sort: 'number' | 'string' | (a, b) => number | false`. Strings use natural
  ordering (`v2` before `v10`), missing values sort last in both directions, and
  label plus ID break ties. `tableSortControls({columns, default})` registers a
  "Sort by" choice and a "Changes first" toggle in the host's settings so the
  host persists the sort and agents can inspect or change it.
  `useTableProps(props)` wires those controls up and forwards header clicks via
  `RendererProps.setControl` so headers, settings, and agents stay in sync.
  Without `onSortChange`, headers remain static.
- **Comparisons** — Rows sort by their After version (or Before for removed
  rows), keeping row order fixed throughout playback. A status column explains
  each change in words. In diff mode, changed cells render a `ValueChange` (was
  → now), added and removed rows render as change regions, and rows containing
  changed cells stay neutral to avoid nested change colors. In progress modes,
  each row shows its version in its own step (`rowProgress`, which
  `useTableProps` sets), rows fade in or out in place, and changed cells tint as
  pills during emphasis, plain text at the endpoints.
- **Lines** — Rows own the table's outer frame and internal rules—one line per
  boundary—and paint identically in any sort order. Where a neutral rule meets a
  change-colored rule, the change hue wins: fully colored rows (added, removed,
  renamed) stack above neutral rows holding changed cells, which stack above
  unchanged rows and the frame. The header row's rule belongs to the frame and
  always wins over the first row beneath it. Inside a `Group`, the table serves
  as the body: the group omits its own border and its header band joins directly
  onto the table's frame.
- **Changes scope** — When `scope` (`RendererProps.scope`, wired through
  `useTableProps`) hides unchanged rows, each contiguous hidden run collapses in
  sorted order into a single `Fold` row ("12 unchanged languages", using `noun`)
  that expands in place and shares the table's border rule. A lone hidden row
  between two shown ones stays a row, since its fold would take as much room;
  the table reports it to the host (`useScopeKept`), which then doesn't count it
  among the hidden, and so does `useFolds`. A renderer folding with `foldList`
  itself reports `keptBeyondScope` of its entries the same way; the
  `scope-hidden` renderer check fails a row drawn but counted hidden. A renderer
  that folds this way (or with `useFolds`) declares
  `capabilities: {changesScope: true}`; one passing `MountOptions.scope`
  declares it already. Without it the host opens comparisons on All, so it never
  says rows are hidden that are drawn.
- **Headings** — A heading wraps between its words like its column's cells, so
  long headings narrow the table to its frame instead of pushing it past it. It
  wraps onto at most three lines (`headingLines`, `tableHeadingLines`), then
  ends in an ellipsis, with the whole heading as its tooltip; its accessible
  name is always the whole heading. Pass `headingLines={null}` for no limit, or
  a number for another one, and set a column's own `headingLines` to override
  the table's for that column. The kit's `LineLimitedText` does this for other
  text cut to a number of lines.
- **Statuses** — A row's status of several parts (Renamed, Modified) wraps
  between its parts in the Change column, each part whole on its line. The
  status is laid out even while it fades, so its row keeps its height. A table
  with no room for a column of words takes `statusPlacement="heading"`: each
  row's change is its icon (`ChangeGlyph`) at the end of its heading cell,
  inside the button that selects the row, and there is no Change column. The
  icon's words are its tooltip and what assistive technology hears, so the
  `status-text` check still reads them, and its room is reserved on every row,
  so nothing moves as it fades. The default, `column`, is the Change column.
  Either way the table is comparing, so `changesFirst` puts changed rows first.
- **Rendered content** — A cell's plain text (from `value`, or a string from
  `render`) is a label, centred on its capitals and padded to whole line
  heights. Content `render` draws itself (an element, a `ValueList`) keeps its
  own lines; one line of it is still centred on its capitals in its row, in the
  first column too, so a renderer that wraps a name in an element of its own
  passes the `label-centring` check without CSS.
- **Scrolling** — Tables wider than the frame scroll horizontally in their own
  container with the first column frozen (pass `frozen={false}` to let it scroll
  with the rest).
- **Stripes** — Every other row is drawn on the subtle canvas (`--canvas`), so a
  long row is easy to follow across; pass `striped={false}` to draw every row on
  the raised surface. Rows are counted among item rows alone, so the pattern
  holds in any sort and around folds and group headings. Stripes carry no
  meaning: a row in a change's hue (added, removed, renamed) keeps the raised
  surface under its tint, and a row neutral around its changed cells is striped
  like any other. Rows are marked `data-projections-stripe`, so the checks that
  compare an item across views don't read a row's stripe as emphasis.
- **Groups** — When rows belong to groups (the clauses of each grant),
  `group(row)` returns the row's `{key, label}`. Each group gets one heading row
  across the table, above its rows, so no column repeats its name. Groups keep
  the order of their first rows, a sort orders rows within each group, and the
  Changes scope folds each group's unchanged rows on their own. A heading is no
  item: it is never ringed or marked, and what changed in its group is marked on
  its rows. Rows of no group come first, under no heading.
- **Content that wraps** — A column whose cells hold a list of values
  (`ValueList`) or a passage takes `wrap: true`. It takes the width the table
  has to spare, at least `--pk-table-wrap-min` (12rem), and its cells wrap there
  between items and words. The table is as wide as its frame rather than its
  widest line, so the columns after it stay in view. Other `fill` columns fit
  their content beside it. In the diff, a changed value there is drawn whole,
  old and new, where other columns cut a long one with an ellipsis (its whole
  value in the tooltip).

## How table lines layer

Where two of a table's lines meet or cross, one is drawn on top. The kit makes
every such decision in one place, the ordered lists in
`packages/renderers/kit/src/table-layers.ts`, and derives every z-index in the
table's CSS from them. To change which line wins, reorder a list and run
`npm run tools -- fix`. It regenerates the layers
(`styles/table-layers.generated.css`) and the lists below, and a kit test fails
on a z-index the lists don't name.

Each row is layered by the kind of line it draws: an unchanged row's rules, a
changed row's hue, the heading's rule, and so on. A row's sides are the frame's
sides there, drawn in the row's own kind. A column's own lines (a tinted
column's hairlines, a divider) cross a row's rules only where they rank above
them. They are drawn inside their row, so they can't rank above a line another
row or the frame draws; the generator refuses a list that asks for that.

The heading's rule ranks above the neutral rows because of
[#71](https://github.com/githubnext/projections/pull/71). The rule under the
heading took the color of whichever row the sort put there, so it rarely matched
the frame around the heading.

A change's hue ranks above every neutral line, the heading's rule and the
frame's edges included, so a changed row is outlined on all four sides wherever
the sort puts it. A row drawn neutral around its changed cells stays under the
heading's rule. Where a hue fades at the diff's endpoints, its line under the
heading and on the frame's foot fades to the frame's color, so the heading's
rule still matches the frame there.

<!-- table-layers:start -->

**Where lines meet, which is on top**, top to bottom:

| Layer             | Why                                                                                                                                                                                          |
| ----------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `frame-top`       | The frame's top edge and corners, drawn again over everything outside the scroll box, so the curve they follow isn't thinned by clipping.                                                    |
| `ring`            | A ringed row (hovered, selected or focused): its ring is its edge while it shows, the heading's rule included.                                                                               |
| `change-hue`      | A changed row whose lines carry its hue (added, removed, renamed, or modified with no changed cells): a change's hue wins over every neutral line, so the row is outlined on all four sides. |
| `held-change`     | A modified row drawn around its changed cells keeps its amber edge on all four sides, under a neighbour drawn wholly in its hue.                                                             |
| `heading-rule`    | The heading's rule is the frame's, so between neutral rows it is the frame's color whichever row the sort puts under it (githubnext/projections#71).                                         |
| `held-neutral`    | A row drawn neutral around its changed cells (renamed, its new name a changed cell): gray, so the heading keeps its rule over it.                                                            |
| `frame-foot`      | The frame's bottom edge and corners, over the last row's bottom line, whichever row the sort puts there.                                                                                     |
| `divider`         | A column's divider (`divider`), where a tinted column's hairline would share its edge.                                                                                                       |
| `column-hairline` | A tinted column's hairlines (`tint`), unbroken over the quieter rules between rows.                                                                                                          |
| `row-rule`        | The rules between rows and an unchanged row's sides, the quietest lines.                                                                                                                     |

**A row's parts**, top to bottom:

| Layer            | Why                                                                                                                                |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `sticky-edge`    | A fold's or group heading's own line for the frame's left edge, over the button it spans, in view as the table scrolls.            |
| `row-content`    | The row's own paint and what it holds.                                                                                             |
| `frozen-cell`    | The frozen first column and Change column, over the cells that scroll under them, and under the row, so they never cover its ring. |
| `scrolling-cell` | The cells that scroll sideways under the frozen ones.                                                                              |

**A group holding a table**, top to bottom:

| Layer           | Why                                                                                                                      |
| --------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `group-paint`   | The group's own edge and ring.                                                                                           |
| `group-content` | The table and a group stacked after it, under the group's paint, so they never cover its ring where they reach its edge. |

<!-- table-layers:end -->
