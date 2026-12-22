// How wide a graph card is: the widest line its text needs in either revision, within the card range.
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange, LabelRun} from '@githubnext/projections-renderer-sdk/presentation'
import {statusFitWidth, svgStatusWidth} from './svg-status.js'
import {statusParts, type StatusFit, type StatusPart} from './emphasis.js'
import {cardIconRoom, hasIcon} from './card-icons.js'
import {metricLayout, type CardMetrics} from './card-metrics.js'
import {cardTextWidth, detailText, entityKindLine, kindNote, labelRunsCardWidth, type KindLineText} from './card-text.js'
import {methodLeast, methodRuns} from './card-method.js'
import {cardLabelRuns} from './label-runs.js'
import {cardTextMetrics, cardWidthRange, cardWidthStep} from './constants.js'

/** What decides a graph card's width, besides its entity: the renderer's card text (see `GraphCanvasProps`). */
export interface GraphCardText {
  /** The renderer's kind line for an entity (`GraphCanvasProps.kindLine`); `entityKindLine` of its kind otherwise. */
  kindLine?: ((entity: Entity) => KindLineText | undefined) | undefined
  /** The renderer's declared word for a kind's kind line (`GraphCanvasProps.kindLabel`), which `entityKindLine` shows. */
  kindLabel?: ((kind: string) => string | undefined) | undefined
  /** A short code identifier right of the kind line, such as a version, cut to `cardTextMetrics.detailLength`. */
  detail?: ((entity: Entity) => string | undefined) | undefined
  /** The card's header metrics in reading order (see `GraphCanvasProps.metrics`). */
  metrics?: CardMetrics | undefined
  /** Whether an entity's label is human language, measured in semibold sans whole (`cardLabelRuns`). */
  prose?: ((entity: Entity) => boolean) | undefined
  /** Each entity's label as runs of code and text, each measured in its font; code whole when absent. */
  labelRuns?: ((entity: Entity) => readonly LabelRun[]) | undefined
  /** The request method an entity's label leads with, drawn as a pill (`GraphCanvasProps.method`), which it makes room for. */
  method?: ((entity: Entity) => string | undefined) | undefined
  /** A card's icon before its kind line (`GraphCanvasProps.icon`), which the kind line makes room for. */
  icon?: ((entity: Entity) => string | undefined) | undefined
  /**
   * In a comparison, the parts of a row's status footer (the domain's wording, else the comparison's own), which the
   * card makes room for; leave it out for one revision, which has no status.
   */
  status?: ((row: EntityChange<Entity>) => readonly StatusPart[] | undefined) | undefined
  /** Whether the card shows a comparison, so its width also holds the status footer; one revision has none. */
  comparing?: boolean
  /** How the status footer holds an explanation wider than the card (`StatusFit`): `fit` widens the card for it. */
  statusFit?: StatusFit | undefined
  /**
   * Most lines a label wraps onto (`GraphCanvasProps.labelLines`, `titleLines` by default): the card then needs only
   * its widest line's width.
   */
  labelLines?: number | undefined
  /** The theme's extra-small type size over the default 12: text, and the cards that hold it, scale with it. */
  textScale?: number
}

/**
 * The width a graph card's text needs: its widest line in either revision (the kind line with its icon, its note and
 * the detail at its right, the label or its widest wrapped line, and in a comparison the status footer), between
 * `cardWidthRange.min` and `.max`, rounded up to a multiple of 4. A graph's cards share the widest of their widths
 * (see `graphCardsWidth`), the same at every progress, so no card resizes while scrubbing.
 */
export function graphCardWidth(row: EntityChange<Entity>, text: GraphCardText = {}): number {
  const m = cardTextMetrics
  const scale = text.textScale ?? 1
  const sides = [row.before, row.after].filter((side): side is Entity => side !== undefined)
  const details = sides.map(side => text.detail?.(side)).filter((value): value is string => Boolean(value))
  const detail = Math.max(0, ...details.map(value => cardTextWidth(detailText(value), 'mono', scale)))
  const iconRoom = hasIcon(row, text.icon) ? cardIconRoom : 0
  const runsOf = cardLabelRuns(text)
  const {reserve} = metricLayout(row, text.metrics, false, scale)
  let need = 0
  for (const entity of sides) {
    // A label that wraps needs only its widest line; one cut short, the widest card (the card label width rule).
    const room = cardWidthRange.max - 2 * m.inset
    const method = text.method?.(entity)
    const label = Math.max(
      labelRunsCardWidth(
        methodRuns(runsOf(entity), entity.label, method, scale),
        room,
        entity.kind === 'file' ? 1 : text.labelLines,
        scale,
      ),
      methodLeast(entity.label, method, scale),
    )
    if (entity.kind === 'file') {
      need = Math.max(need, m.fileInset + label + m.inset + reserve)
      continue
    }
    const kind = text.kindLine?.(entity) ?? entityKindLine(entity.kind, text.kindLabel?.(entity.kind))
    const note = kindNote(kind, entity.confidence === 'inferred')
    const kindWidth =
      iconRoom +
      cardTextWidth(kind.text, kind.identifier ? 'mono' : 'prose', scale) +
      (note ? cardTextWidth(` · ${note}`, 'prose', scale) : 0)
    need = Math.max(need, 2 * m.inset + Math.max(label, kindWidth + (detail ? m.detailGap + detail : 0) + reserve))
  }
  if (text.comparing) {
    const parts = text.status?.(row) ?? statusParts(row)
    need = Math.max(need, 2 * m.inset + svgStatusWidth(parts, row, scale))
    if (text.statusFit === 'fit') need = Math.max(need, statusFitWidth(parts, cardWidthStep, scale, row))
  }
  // An icon takes room of its own: the widest card is that much wider, so its text keeps the room it had.
  return Math.min(
    cardWidthRange.max + Math.ceil(iconRoom + reserve),
    Math.max(cardWidthRange.min, Math.ceil(need / cardWidthStep) * cardWidthStep),
  )
}

/**
 * How wide each row's heading is drawn were it a boundary (`boundaryHeadingWidth`), by ID, for routes to keep off
 * (`GraphTransitionOptions.headings`); none where the graph draws no boundaries (`compound` is false).
 */
export function boundaryHeadingWidths(
  rows: readonly EntityChange<Entity>[],
  compound: boolean | readonly string[],
  text: Pick<GraphCardText, 'kindLine' | 'kindLabel' | 'icon' | 'textScale'>,
): ReadonlyMap<string, number> | undefined {
  if (compound === false) return undefined
  return new Map(rows.map(row => [row.id, boundaryHeadingWidth(row, text)] as const))
}

/**
 * How wide a boundary's heading is drawn (`GroupNode`): its icon, its kind line (whole, as the diff draws it, or cut to
 * `kindLineLength`; the kind's `kindLabel` noun and its colon where none is declared) and its label, on one line after the boundary's inset, the wider of its revisions. Routes keep off
 * it (`LayoutNode.heading`).
 */
export function boundaryHeadingWidth(
  row: EntityChange<Entity>,
  text: Pick<GraphCardText, 'kindLine' | 'kindLabel' | 'icon' | 'textScale'> = {},
): number {
  const scale = text.textScale ?? 1
  const iconRoom = hasIcon(row, text.icon) ? cardIconRoom : 0
  const sides = [row.before, row.after].filter((side): side is Entity => side !== undefined)
  const widths = sides.map(entity => {
    // As `groupHeading` draws it: a declared kind line, or the kind's noun (its `kindLabel`), a word followed by a colon.
    const given = text.kindLine?.(entity)
    const kind = given ?? entityKindLine(entity.kind, text.kindLabel?.(entity.kind))
    const prefix = !given && !kind.identifier ? `${kind.text}:` : kind.text
    const kindWidth = cardTextWidth(prefix, kind.identifier ? 'mono' : 'prose', scale)
    return iconRoom + kindWidth + cardTextWidth(' ', 'prose', scale) + cardTextWidth(entity.label, 'mono', scale)
  })
  return Math.ceil(Math.max(0, ...widths))
}

/** The one width a graph's cards share: the widest any of its rows' text needs (see `graphCardWidth`). */
export function graphCardsWidth(rows: readonly EntityChange<Entity>[], text: GraphCardText = {}): number {
  return rows.reduce<number>((widest, row) => Math.max(widest, graphCardWidth(row, text)), cardWidthRange.min)
}
