// A route's label in a diff card, as its method's pill or pills lead it: one route, a relabeled one's old and new, or
// one whose method alone changed, drawn on one line as `HttpMethod` draws a changed method.
import type {Entity, LabelFormat} from '@githubnext/projections-schemas'
import {normalizedRuns, runsFormat} from '@githubnext/projections-renderer-sdk/presentation'
import {cardTextWidth} from '../card-text.js'
import {changedMethodRoom, labelMethod, methodLeast, methodRoom} from '../card-method.js'
import {svgMethodMetrics} from '../constants.js'
import type {LabelRun} from '../label-runs.js'
import {runsAfter} from '../run-slices.js'
import type {DiffCardInput, DiffCardLine} from './metrics.js'

/** A card's label as a diff card lays it out, a line or more. */
export interface Label {
  text: string
  /** Its runs as laid out, which join to `text`: a pill's room is a run of code in place of its method. */
  runs: readonly LabelRun[]
  /** The one format its runs have, or `mixed`. */
  format: LabelFormat | 'mixed'
  tone?: 'was' | 'now'
  /** The request method it leads with, laid out as its pill's room (`methodLabel`). */
  method?: string | undefined
  /** The label as written, for a line with too little room for its pill (`svgMethodMetrics.pathLeast`). */
  plain?: string
  /** Its runs as written, with `plain`. */
  plainRuns?: readonly LabelRun[]
  /** The method it had, where its method alone changed: drawn before it with the change arrow (`changedMethodRoom`). */
  was?: string
  /** A relabeled route's old or new label, its method different from the other's: drawn as a change pill. */
  replaced?: 'removed' | 'added'
}

/**
 * The one label of a route whose method changed and whose path didn't (`GET /version` to `HEAD /version`): its new
 * method, room for the old pill, the change arrow and the new pill (`changedMethodRoom`), then the path. None for any
 * other change, or where a line of `room` characters has too little room for the pills and some of the path.
 */
function methodChange(
  before: Entity,
  after: Entity,
  method: DiffCardInput['method'],
  runsOf: (side: Entity) => readonly LabelRun[],
  room: number,
  scale: number,
): Label | undefined {
  const was = labelMethod(before.label, method?.(before))
  const now = labelMethod(after.label, method?.(after))
  if (was === undefined || now === undefined || was === now) return undefined
  const path = after.label.slice(now.length + 1)
  if (before.label.slice(was.length + 1) !== path) return undefined
  const lead = changedMethodRoom(was, now, scale)
  if (room - lead < svgMethodMetrics.pathLeast) return undefined
  const plainRuns = runsOf(after)
  const runs = normalizedRuns([{text: now.padEnd(lead), format: 'code'}, ...runsAfter(plainRuns, now.length + 1)])
  return {text: now.padEnd(lead) + path, runs, format: runsFormat(runs), method: now, was, plain: after.label, plainRuns}
}

/** A relabeled route's old and new labels, their pills change pills where their methods differ. */
function replaced([was, now]: [Label, Label]): Label[] {
  if (was.method === undefined || now.method === undefined || was.method === now.method) return [was, now]
  return [
    {...was, replaced: 'removed'},
    {...now, replaced: 'added'},
  ]
}

/**
 * A diff card's labels: its own (`entity`'s), or a relabeled card's old then new (`labelOf`), or the one line of a route
 * whose method alone changed (`methodChange`, its runs `runsOf` the new label's), on lines of `room` characters.
 */
export function routeLabels(
  input: DiffCardInput,
  entity: Entity,
  labelOf: (side: Entity, tone?: 'was' | 'now') => Label,
  runsOf: (side: Entity) => readonly LabelRun[],
  room: number,
  scale: number,
): Label[] {
  const {before, after} = input
  if (!before || !after || before.label === after.label) return [labelOf(entity)]
  const change = methodChange(before, after, input.method, runsOf, room, scale)
  if (change) return [change]
  return replaced([labelOf(before, 'was'), labelOf(after, 'now')])
}

/** The characters a label's pill or pills take before its text: none, one pill's room, or a changed method's. */
export function pillRoom(label: Label, scale: number): number {
  if (label.method === undefined) return 0
  if (label.was === undefined) return methodRoom(label.method, scale)
  return changedMethodRoom(label.was, label.method, scale)
}

/** The least width a label needs on its first line to draw its pills and some of its path (`methodLeast`). */
export function pillLeast(label: Label, scale: number): number {
  if (label.was === undefined) return methodLeast(label.plain ?? label.text, label.method, scale)
  return (pillRoom(label, scale) + svgMethodMetrics.pathLeast) * cardTextWidth('x', 'mono', scale)
}

/** The pills a label's first line leads with, `left` from the card's left side (`DiffCardLine.method`). */
export function lineMethod(label: Label, method: string, left: number, scale: number): NonNullable<DiffCardLine['method']> {
  return {
    name: method,
    x: left,
    textScale: scale,
    ...(label.was === undefined ? {} : {was: label.was}),
    ...(label.replaced === undefined ? {} : {replaced: label.replaced}),
  }
}
