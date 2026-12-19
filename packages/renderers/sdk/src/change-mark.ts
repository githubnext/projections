// The change marks the summary bars set before each change count (`ChangeMark`): added, removed and modified drawn
// for their small size on whole pixels, rather than an icon's 24-unit drawing scaled to it, which lands between pixels.
import {createElement, type ReactNode} from 'react'
import {
  changeMarkAmplitude,
  changeMarkBox,
  changeMarkGap,
  changeMarkLength,
  changeMarkRise,
  changeMarkStroke,
  changeMarkWaveSteps,
} from './constants.js'
import type {SummaryDelta} from './summary.js'

/** A solid bar of a change mark, in CSS px from its box's top left: whole pixels, so it draws crisp. */
export interface ChangeMarkBar {
  /** Its left edge. */
  x: number
  /** Its top edge. */
  y: number
  /** Its width: the mark's length across, or its stroke down. */
  width: number
  /** Its height: the mark's stroke across, or its length down. */
  height: number
}

/**
 * A change mark drawn for its size, in CSS px: `+` two bars and `−` one, each on whole pixels; `~` one period of a sine
 * through `wave`, its ends level on the bars' centre line. `width` ends at its ink (the gap after it is the drawer's),
 * `height` is its box, and `centre` the height of the bars' centre line from its top; the drawer sets the bars'
 * lower edge `changeMarkRise` above the baseline.
 */
export interface ChangeMarkDrawing {
  /** Its width, from its box's left edge to the end of its ink. */
  width: number
  /** Its box's height. */
  height: number
  /** The height of the bars' centre line from the box's top, which the wave swings about. */
  centre: number
  /** The width of its strokes: the bars' thickness and the wave's line. */
  stroke: number
  /** Its solid bars: two for `+`, one for `−`, none for `~`. */
  bars: readonly ChangeMarkBar[]
  /** The points `~`'s line passes through, left to right; absent for `+` and `−`. */
  wave?: readonly (readonly [number, number])[]
}

/** Where the bars start, across and down: the box's middle, rounded to a whole pixel. */
const start = Math.ceil((changeMarkBox - changeMarkLength) / 2)
/** The row (and column) the bars' stroke starts on: the middle of their length. */
const middle = start + Math.floor((changeMarkLength - changeMarkStroke) / 2)
const centre = middle + changeMarkStroke / 2
const across: ChangeMarkBar = {x: start, y: middle, width: changeMarkLength, height: changeMarkStroke}
const down: ChangeMarkBar = {x: middle, y: start, width: changeMarkStroke, height: changeMarkLength}

/** One period of a sine from the wave's start to its end, its round caps inside the bars' length. */
function wave(): [number, number][] {
  const from = start + changeMarkStroke / 2
  const to = start + changeMarkLength - changeMarkStroke / 2
  return Array.from({length: changeMarkWaveSteps + 1}, (_, step) => {
    const along = step / changeMarkWaveSteps
    return [from + (to - from) * along, centre - changeMarkAmplitude * Math.sin(2 * Math.PI * along)]
  })
}

const drawings: Record<SummaryDelta, ChangeMarkDrawing> = {
  added: {width: start + changeMarkLength, height: changeMarkBox, centre, stroke: changeMarkStroke, bars: [across, down]},
  removed: {width: start + changeMarkLength, height: changeMarkBox, centre, stroke: changeMarkStroke, bars: [across]},
  modified: {width: start + changeMarkLength, height: changeMarkBox, centre, stroke: changeMarkStroke, bars: [], wave: wave()},
}

/** The drawing of `change`'s mark (`ChangeMark` draws it). */
export function changeMarkDrawing(change: SummaryDelta): ChangeMarkDrawing {
  return drawings[change]
}

/**
 * `change`'s mark, `+`, `−` or `~`, in the text's color, to set before a change count inside the count's text: the
 * kit's change glyphs without their disc, drawn for their size on whole pixels (`changeMarkDrawing`), crisp at 1× and 2×
 * where a font's signs blur (its `~` into a dash). It takes no height in the line: its bars start a whole
 * `changeMarkRise` pixels above the baseline, about the text's mid-cap, so the count keeps its baseline, and `changeMarkGap` separates it from the count. Hidden from
 * assistive technology, which hears the count's words (`summaryDeltaWords`).
 */
export function ChangeMark({change}: {change: SummaryDelta}): ReactNode {
  const drawing = drawings[change]
  const shapes: ReactNode[] = drawing.bars.map(bar =>
    createElement('rect', {
      key: `${bar.x} ${bar.y} ${bar.width} ${bar.height}`,
      ...bar,
      fill: 'currentColor',
      shapeRendering: 'crispEdges',
    }),
  )
  if (drawing.wave) {
    shapes.push(
      createElement('polyline', {
        key: 'wave',
        points: drawing.wave.map(([x, y]) => `${x},${y}`).join(' '),
        fill: 'none',
        stroke: 'currentColor',
        strokeWidth: drawing.stroke,
        strokeLinecap: 'round',
        strokeLinejoin: 'round',
      }),
    )
  }
  const svg = createElement(
    'svg',
    {width: drawing.width, height: drawing.height, viewBox: `0 0 ${drawing.width} ${drawing.height}`, style: {display: 'block'}},
    ...shapes,
  )
  const placed = createElement(
    'span',
    {style: {position: 'absolute', left: 0, bottom: changeMarkRise - (drawing.height - drawing.centre - drawing.stroke / 2)}},
    svg,
  )
  return createElement(
    'span',
    {
      'aria-hidden': 'true',
      'data-change-mark': change,
      style: {display: 'inline-block', position: 'relative', width: drawing.width, height: 0, marginInlineEnd: changeMarkGap},
    },
    placed,
  )
}
