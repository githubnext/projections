import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entity} from '@githubnext/projections-schemas'
import {cardIconRoom, isCardIconName, type CardIconName} from './card-icons.js'
import {cardTextMetrics} from './constants.js'
import {transitionText} from './diff-card/transition.js'

/** A number or formatted value with its unit at the right of a graph card's kind line. */
export interface CardMetric {
  /** Number or formatted value, without its unit. */
  value: number | string
  /** Label following the value, written once for a transition. */
  unit: string
  /** Optional glyph before the value. */
  icon?: CardIconName
}

/** Metrics to show on a card, in reading order. Match revisions by unit and icon, then occurrence. */
export type CardMetrics = (entity: Entity) => readonly CardMetric[] | undefined

interface Sides {
  before?: Entity | undefined
  after?: Entity | undefined
}

function byUnit(entity: Entity | undefined, metrics: CardMetrics) {
  const values = entity ? metrics(entity) : undefined
  return new Map(keyed(values ?? [], metric => JSON.stringify([metric.unit, metric.icon])))
}

/**
 * One fixed slot per metric, measured from the right edge of the header. While scrubbing, even a value
 * that comes or goes keeps its slot, and a change takes the wider side. In the diff it takes the entire
 * transition, with the unit written only once.
 */
export function metricLayout(row: Sides, metrics: CardMetrics | undefined, diff: boolean, scale: number) {
  if (!metrics) return {slots: [], reserve: 0}
  const before = byUnit(row.before, metrics)
  const after = byUnit(row.after, metrics)
  const keys = new Set([...after.keys(), ...before.keys()])
  let reserve = 0
  const slots = [...keys].toReversed().map(key => {
    const left = before.get(key)
    const right = after.get(key)
    const metric = right ?? left
    if (!metric) throw new Error('Missing header metric for a measured slot')
    const {unit, icon} = metric
    const was = left && String(left.value)
    const now = right && String(right.value)
    const changed = Boolean(row.before && row.after) && was !== now
    const transition = diff && changed && was !== undefined && now !== undefined ? transitionText(was, now) : undefined
    const length = transition?.length ?? Math.max(was?.length ?? 0, now?.length ?? 0)
    const end = reserve
    reserve += (length + 1 + unit.length) * cardTextMetrics.monoAdvance * scale
    const glyph = isCardIconName(icon) ? icon : undefined
    if (glyph) reserve += cardIconRoom
    const start = reserve
    reserve += cardTextMetrics.detailGap
    return {key, was, now, changed, unit, glyph, start, end}
  })
  return {slots: slots.toReversed(), reserve}
}
