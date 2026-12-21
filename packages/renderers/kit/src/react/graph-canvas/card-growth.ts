// How much taller cards grow for what they hold beyond a kind line and a one-line label.
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {cardTextMetrics, cardWidthRange, titleLines} from '../../card-text.js'
import {labelLinesSpan, methodLabelRunLines} from '../../card-method.js'
import {cardLabelRuns} from '../../label-runs.js'
import type {GraphCanvasProps} from './props.js'
import {cardSection, type CardBand} from '../../graph-canvas/band.js'
import {bandMetrics, cardFooterHeight, statusFitMetrics} from '../../constants.js'
import {statusFitLines} from '../../svg-status.js'
import {classifyChange, statusParts} from '../../emphasis.js'
import {statusNode} from './settled-callbacks.js'
import type {GraphFrame, TransitionNode} from '../../graph-transition.js'
import type {Point} from '../../edge-arrows.js'
import {inwardNormal} from '../../splines.js'
import {followEndpoints} from '../../follow-endpoints.js'
import {isDrawn} from '../../policy/emphasis.js'

export type MeasuredSection = ReturnType<typeof cardSection> & {footer: number; growth: number}

/** Keep the layout's headroom for playback, but grow the visible footer down from the last fact. */
export function playbackFooters(frame: GraphFrame, sections: ReadonlyMap<string, MeasuredSection>, sign: GraphCanvasProps['sign']) {
  const visible = new Map(sections)
  const shrinking = new Map<string, {node: TransitionNode; trim: number}>()
  const nodes = frame.nodes.map(node => {
    const section = sections.get(node.id)
    if (!section || section.footer === 0 || node.group) return node
    const strength = sign(node)
    const footer = isDrawn(strength) ? Math.round(section.footer * Math.min(1, strength)) : 0
    const trim = section.footer - footer
    if (!trim) return node
    visible.set(node.id, {...section, footer})
    shrinking.set(node.id, {node, trim})
    return {...node, height: node.height - trim, y: node.y - trim / 2}
  })
  // Top ports stay fixed, bottom ports follow the rim, and side ports keep their relative position.
  const offset = (id: string, point: Point) => {
    const change = shrinking.get(id)
    if (!change) return {x: 0, y: 0}
    const {node, trim} = change
    const box = {...node, x: node.x - node.width / 2, y: node.y - node.height / 2}
    const normal = inwardNormal(point, box)
    const fraction = normal.x ? (point.y - box.y) / node.height : (1 - normal.y) / 2
    return {x: 0, y: -trim * fraction}
  }
  const edges = frame.edges.map(edge => {
    if (!shrinking.has(edge.fromId) && !shrinking.has(edge.toId)) return edge
    const first = edge.points[0]
    const last = edge.points.at(-1)
    if (!first || !last) return edge
    const points = followEndpoints(edge.points, offset(edge.fromId, first), offset(edge.toId, last))
    return {...edge, points}
  })
  return {frame: {...frame, nodes, edges}, sections: visible}
}

/** The height of a status footer whose explanation takes `lines` lines (`StatusFit` `fit`): one line's by default. */
export function statusFooterHeight(lines = 1): number {
  return cardFooterHeight + (lines - 1) * statusFitMetrics.line
}

/**
 * The lines each card's fitting status takes (`StatusFit` `fit`) where it takes more than one, at the card's width:
 * outside the diff a card grows for them (`statusLineGrowth`), as a diff card lays them out itself.
 */
export function statusLineCounts(
  rows: readonly EntityChange<Entity>[],
  props: Pick<GraphCanvasProps, 'describeStatus' | 'statusFit' | 'comparing'> & {laidOut: boolean},
  widths: ReadonlyMap<string, number>,
  scale: number,
): Map<string, number> | undefined {
  // Diff cards lay their status out themselves (`laidOut`); one revision has none.
  if (props.statusFit !== 'fit' || props.laidOut || !props.comparing) return undefined
  const counts = new Map<string, number>()
  for (const row of rows) {
    if (classifyChange(row) === 'unchanged') continue
    const parts = props.describeStatus?.(statusNode(row)) ?? statusParts(row)
    const lines = statusFitLines(parts, widths.get(row.id) ?? cardWidthRange.min, scale, row)
    if (lines > 1) counts.set(row.id, lines)
  }
  return counts.size ? counts : undefined
}

/** The lines each card's fitting status takes: as its diff card laid them out (`cards`), else as it grew for them. */
export function statusLinesOf(
  cards: ReadonlyMap<string, {statusLines?: number}> | undefined,
  counts: ReadonlyMap<string, number> | undefined,
): (id: string) => number | undefined {
  return id => cards?.get(id)?.statusLines ?? counts?.get(id)
}

/** How much taller each card grows for its status's further lines (`statusLineCounts`). */
export function statusLineGrowth(counts: ReadonlyMap<string, number> | undefined): Map<string, number> | undefined {
  return counts && new Map([...counts].map(([id, lines]) => [id, statusFooterHeight(lines) - cardFooterHeight]))
}

/** Measure once, then share the placed rows with the drawing. */
export function cardSections(
  rows: readonly EntityChange<Entity>[],
  band: CardBand | undefined,
  widths: ReadonlyMap<string, number>,
  scale: number,
  diff: boolean,
  comparing: boolean,
  locale?: string,
  statusLines?: (id: string) => number | undefined,
): Map<string, MeasuredSection> | undefined {
  if (!band) return undefined
  const result = new Map<string, MeasuredSection>()
  for (const row of rows) {
    const section = cardSection(row, band, widths.get(row.id) ?? bandMetrics.width, scale, diff, locale)
    if (!section.height) continue
    // The base comparison height already includes a footer, and its status's further lines. Reclaim them before routing
    // if this row never has a status.
    const status = statusFooterHeight(statusLines?.(row.id))
    const footer = comparing && classifyChange(row) !== 'unchanged' ? status : 0
    const growth = section.height + footer - (comparing ? status : 0)
    result.set(row.id, {...section, footer, growth})
  }
  return result
}

/**
 * How much taller each card grows for its label's wrapped lines (see `GraphCanvasProps.labelLines`, `titleLines` by
 * default), so the layout places every card at its height and none overlaps another: a line for each
 * beyond the first that either revision needs, so a card never resizes while scrubbing. A file card's path stays on
 * one line. `reserve` is the room a row's card keeps free at its right (an expander's).
 */
export function labelGrowth(
  rows: readonly EntityChange<Entity>[],
  props: Pick<GraphCanvasProps, 'labelLines' | 'prose' | 'labelRuns' | 'method'>,
  widths: ReadonlyMap<string, number>,
  textScale: number,
  reserve: (row: EntityChange<Entity>) => number,
): Map<string, number> | undefined {
  const max = props.labelLines ?? titleLines
  if (max <= 1) return undefined
  const growth = new Map<string, number>()
  const runsOf = cardLabelRuns(props)
  const widest = cardWidthRange.max - 2 * cardTextMetrics.inset
  for (const row of rows) {
    const sides = [row.before, row.after].filter((side): side is Entity => side !== undefined && side.kind !== 'file')
    const span = Math.max(
      0,
      ...sides.map(side => {
        const room = (widths.get(row.id) ?? 0) - 2 * cardTextMetrics.inset - reserve(row)
        // Where a label breaks: the card label wrap rule, with a route's pill in place of its method, as its card
        // draws it (see `methodLabelRunLines`).
        const {lines, method} = methodLabelRunLines(runsOf(side), side.label, props.method?.(side), room, widest, max, textScale)
        return labelLinesSpan(
          lines.map(line => line.map(run => run.text).join('')),
          method,
        )
      }),
    )
    if (span > 0) growth.set(row.id, span)
  }
  return growth
}

/** Each card's growth from its badge rows, its label's wrapped lines and its subtitle, added up; undefined when none grows. */
export function totalGrowth(...parts: (ReadonlyMap<string, number> | undefined)[]): Map<string, number> | undefined {
  const present = parts.filter(part => part !== undefined)
  if (!present.length) return undefined
  const total = new Map<string, number>()
  for (const part of present) for (const [id, height] of part) total.set(id, (total.get(id) ?? 0) + height)
  return total
}
