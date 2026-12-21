// A route's label on a card that draws its request method as a pill (`SvgHttpMethod`): the room the pill takes in the
// label's text or runs, and how the label is measured, wrapped and cut with it.
import {normalizedRuns, runsFormat, type LabelRun} from '@githubnext/projections-renderer-sdk/presentation'
import {cardLabelLines, cardLabelRunLines, cardLabelWrapRoom, cardTextWidth} from './card-text.js'
import {cutRuns} from './label-runs.js'
import {cutKeepingEnd} from './cut.js'
import {runsAfter, runsText} from './run-slices.js'
import {cardTextMetrics, svgMethodMetrics, titleLines} from './constants.js'
import {changeArrowGlyph} from './change-arrow.js'

/** The width of a request method's pill in an SVG card (`SvgHttpMethod`): its method in code, and its padding, in whole units. */
export function svgMethodWidth(method: string, textScale = 1): number {
  return Math.ceil(cardTextWidth(method, 'mono', textScale) + 2 * svgMethodMetrics.padding)
}

/** Whether a label's first line leads with `method`'s pill room (`methodLabel`): the method, then a space. */
export function leadsWithMethod(lines: readonly string[], method: string | undefined): method is string {
  return method !== undefined && (lines[0]?.startsWith(`${method} `) ?? false)
}

/**
 * How much further than `line` apart a line that leads with a request method's pill stands from the line beside it,
 * so the two keep the pill's pitch (`svgMethodMetrics.pitch`) and the pill clears the other line's text.
 */
export function methodLineExtra(line: number): number {
  return Math.max(0, svgMethodMetrics.pitch - line)
}

/**
 * How far a graph card's label's last baseline stands under its first: `cardTextMetrics.labelLine` for each line past
 * the first, and the pill's pitch (`methodLineExtra`) under a first line that leads with one.
 */
export function labelLinesSpan(lines: readonly string[], method: string | undefined): number {
  if (lines.length <= 1) return 0
  const extra = leadsWithMethod(lines, method) ? methodLineExtra(cardTextMetrics.labelLine) : 0
  return (lines.length - 1) * cardTextMetrics.labelLine + extra
}

/**
 * How many characters of code a request method's pill and the gap after it take in a card's text (`SvgHttpMethod`):
 * a route's label is measured, wrapped and cut with that room in place of its method and space (`methodLabel`).
 */
export function methodRoom(method: string, textScale = 1): number {
  return Math.ceil((svgMethodWidth(method, textScale) + svgMethodMetrics.gap) / cardTextWidth('x', 'mono', textScale))
}

/**
 * How many characters of code a method that changed takes in a card's text, drawn as `HttpMethod` draws one with
 * `was` (`SvgHttpMethodChange`): its old pill, the kit's change arrow and its new pill, a gap between each, and the gap
 * before the path.
 */
export function changedMethodRoom(was: string, now: string, textScale = 1): number {
  const {gap} = svgMethodMetrics
  const width = svgMethodWidth(was, textScale) + gap + changeArrowGlyph.width + gap + svgMethodWidth(now, textScale) + gap
  return Math.ceil(width / cardTextWidth('x', 'mono', textScale))
}

/**
 * The method a card draws as a pill (`SvgHttpMethod`): one of at most `svgMethodMetrics.longest` characters. A longer
 * one (a route many methods share) stays part of its label's text, so no pill is wider than a card holds.
 */
export function pillMethod(method: string | undefined): string | undefined {
  return method !== undefined && method.length <= svgMethodMetrics.longest ? method : undefined
}

/**
 * A label that leads with `method` and a space (`GET /api/orders`), as a card measures it when it draws the method as
 * a pill (`pillMethod`): the method, then spaces to its pill's room (`methodRoom`), then the rest. Any other label, or
 * one whose method stays text, is itself.
 */
export function methodLabel(label: string, method: string | undefined, textScale = 1): string {
  const pilled = labelMethod(label, method)
  if (pilled === undefined) return label
  return pilled.padEnd(methodRoom(pilled, textScale)) + label.slice(pilled.length + 1)
}

/** The method a label's pill draws: `method`, where a pill holds it (`pillMethod`) and the label leads with it and a space. */
export function labelMethod(label: string, method: string | undefined): string | undefined {
  const pilled = pillMethod(method)
  return pilled !== undefined && label.startsWith(`${pilled} `) ? pilled : undefined
}

/**
 * The least width, in card units, a label that leads with `method` needs on its first line to draw it as a pill: the
 * pill's room and some of its path (`svgMethodMetrics.pathLeast`); none for a label that doesn't. A card is never sized
 * narrower, so its pill is drawn whatever width its graph's cards share.
 */
export function methodLeast(label: string, method: string | undefined, textScale = 1): number {
  const pilled = labelMethod(label, method)
  return pilled === undefined ? 0 : (methodRoom(pilled, textScale) + svgMethodMetrics.pathLeast) * cardTextWidth('x', 'mono', textScale)
}

/**
 * A label on its lines as `cardLabelLines` lays it out, with its method's pill room (`methodLabel`) kept whole, and the
 * method its first line leads with as a pill: where the label is cut on its first line (a card of one label line), only
 * the path after the room is cut. On a line with too little room for the pill and some of its path
 * (`svgMethodMetrics.pathLeast`), the label is laid out as text, its method too, and no method is drawn as a pill.
 * Given `widest` (a line of the widest card), it breaks by the card label wrap rule, as a diff card's label does.
 */
export function methodLabelLines(
  label: string,
  method: string | undefined,
  room: number,
  max: number = titleLines,
  textScale = 1,
  widest?: number,
): {lines: string[]; method: string | undefined} {
  // Where it breaks: the card label wrap rule (`cardLabelWrapRoom`) on lines of the widest card, given `widest`.
  const wrap = (text: string) => (widest === undefined ? room : cardLabelWrapRoom(text, widest, room, max))
  const pilled = labelMethod(label, method)
  if (pilled === undefined || room - methodRoom(pilled, textScale) < svgMethodMetrics.pathLeast) {
    return {lines: cardLabelLines(label, wrap(label), max), method: undefined}
  }
  const measured = methodLabel(label, pilled, textScale)
  const lines = cardLabelLines(measured, wrap(measured), max)
  const lead = pilled.padEnd(methodRoom(pilled, textScale))
  if (lines[0]?.startsWith(lead)) return {lines, method: pilled}
  return {lines: [lead + cutKeepingEnd(measured.slice(lead.length), room - lead.length)], method: pilled}
}

/**
 * A label's runs as a card measures them where it draws `method` as a pill (`methodLabel`): a code run of the pill's
 * room (`methodRoom`) in place of the method and its space, then the rest of the label in its own runs. Any other
 * label's runs are themselves.
 */
export function methodRuns(runs: readonly LabelRun[], label: string, method: string | undefined, textScale = 1): LabelRun[] {
  const pilled = labelMethod(label, method)
  if (pilled === undefined) return [...runs]
  return normalizedRuns([{text: pilled.padEnd(methodRoom(pilled, textScale)), format: 'code'}, ...runsAfter(runs, pilled.length + 1)])
}

/**
 * A label's runs on their lines, as `methodLabelLines` lays out its text: with its method's pill room kept whole
 * (`methodRuns`) and the method its first line leads with as a pill, on lines `room` card units wide that break by the
 * card label wrap rule on a card whose label lines are `widest` units (`cardLabelRunLines`). Where it is cut on its
 * first line, only what follows the room is cut, keeping its end; on a line with too little room for the pill and some
 * of its path (`svgMethodMetrics.pathLeast`), the label is laid out as written, its method too, and draws no pill.
 */
export function methodLabelRunLines(
  runs: readonly LabelRun[],
  label: string,
  method: string | undefined,
  room: number,
  widest: number,
  max: number = titleLines,
  textScale = 1,
): {lines: LabelRun[][]; method: string | undefined} {
  const pilled = labelMethod(label, method)
  const advance = cardTextWidth('x', 'mono', textScale)
  const characters = Math.floor(room / advance)
  if (pilled === undefined || characters - methodRoom(pilled, textScale) < svgMethodMetrics.pathLeast) {
    return {lines: cardLabelRunLines(runs, room, widest, max, textScale), method: undefined}
  }
  const measured = methodRuns(runs, label, pilled, textScale)
  const lines = cardLabelRunLines(measured, room, widest, max, textScale)
  const lead = pilled.padEnd(methodRoom(pilled, textScale))
  if (runsText(lines[0] ?? []).startsWith(lead)) return {lines, method: pilled}
  const rest = runsAfter(measured, lead.length)
  // A path in code is cut as `methodLabelLines` cuts it, by characters; runs that hold words, run by run.
  const kept =
    runsFormat(rest) === 'code'
      ? [{text: cutKeepingEnd(runsText(rest), characters - lead.length), format: 'code' as const}]
      : cutRuns(rest, room - lead.length * advance, textScale, 'start')
  return {lines: [normalizedRuns([{text: lead, format: 'code'}, ...kept])], method: pilled}
}
