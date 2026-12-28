import {useLayoutEffect, useRef, useState, type RefObject} from 'react'
import {changedValue} from '@githubnext/projections-renderer-sdk/presentation'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {transitionArrow} from '../../diff-card/transition.js'
import {placeMetrics, type MetricSlot} from '../../card-metrics.js'
import {toldApartFades} from '../../told-apart.js'
import {mostlyShown} from '../../constants.js'
import {useHeldPane} from '../shell/frame.js'
import {CardIconGlyph} from './card-icon.js'
import type {CardLinesLayout} from './card-lines.js'

/**
 * Describe exactly the numbers on the card, including transitions the field list leaves out: in the diff as the
 * comparison tells a change's values apart (a presentation field's unmarked value too), and otherwise the text drawn
 * most, of those it crossfades through (`toldApartFades`), or the revision it crosses over to when two are drawn alike.
 * A value that didn't change is told apart once the change is mostly shown (`told`, see `toldShare`), else written as
 * its revision alone writes it (`MetricSlot.wasAlone`).
 */
export function metricWords({slots}: CardLinesLayout['metrics'], diff: boolean, local: number, told = 0): string {
  const apart = diff || told >= mostlyShown
  return slots
    .map(({was, now, wasAlone, nowAlone, changed, unit}) => {
      if (diff && changed) return `, ${was ?? 'absent'} to ${now ?? 'absent'} ${unit}`
      const [before, after] = apart ? [was, now] : [wasAlone, nowAlone]
      const crossed = changed && !showsAfter(local) ? before : after
      const drawn = changed && was !== undefined && now !== undefined ? mostDrawn(was, wasAlone, now, nowAlone, local, told) : undefined
      const displayed = changed ? (drawn ?? crossed) : (after ?? before)
      return displayed === undefined ? '' : `, ${displayed} ${unit}`
    })
    .join('')
}

/** The text a changed value draws most at `local` and `told` (`toldApartFades`), or none when two are drawn alike. */
function mostDrawn(was: string, wasAlone: string | undefined, now: string, nowAlone: string | undefined, local: number, told: number) {
  const fades = toldApartFades({told: was, alone: wasAlone ?? was}, {told: now, alone: nowAlone ?? now}, local, told)
  const most = Math.max(...fades.map(fade => fade.opacity))
  const drawn = fades.filter(fade => fade.opacity === most)
  return drawn.length === 1 ? drawn[0]?.text : undefined
}

/**
 * Each slot's widest text as drawn (`getComputedTextLength`, its value or transition with its unit, in card units),
 * measured before paint and again whenever a text's drawn size changes (a font loads, or the environment changes the
 * type); none outside a browser, where `placeMetrics` uses the estimate.
 * Every value a slot can show is drawn at every progress of its step (a change crossfades through its texts), so the
 * widest is measurable now; what a slot draws changes with its texts and whether a pane is held.
 */
function useMeasuredWidths(
  slots: readonly MetricSlot[],
  diff: boolean,
  held: boolean,
): {
  refs: RefObject<(SVGGElement | null)[]>
  widths: readonly (number | undefined)[]
} {
  const refs = useRef<(SVGGElement | null)[]>([])
  const [widths, setWidths] = useState<readonly (number | undefined)[]>([])
  const count = slots.length
  // What the slots draw (each slot's key names its field, unit and icon, so a new key is a new group of texts): they
  // are a new array on every render, so they are measured again only when this changes.
  const drawn = JSON.stringify([
    diff,
    held,
    slots.map(({key, was, now, wasAlone, nowAlone, changed}) => [key, was, now, wasAlone, nowAlone, changed]),
  ])
  useLayoutEffect(() => {
    const measure = () => {
      const next = Array.from({length: count}, (_, index) => {
        const texts = [...(refs.current[index]?.querySelectorAll('text') ?? [])]
        return texts.length ? Math.max(...texts.map(text => text.getComputedTextLength())) : undefined
      })
      setWidths(known => (next.every((width, index) => width === known[index]) && next.length === known.length ? known : next))
    }
    measure()
    if (typeof ResizeObserver === 'undefined') return undefined
    // Moving a text doesn't resize it, so placing the slots never measures them again.
    const observer = new ResizeObserver(measure)
    for (const group of refs.current.slice(0, count)) for (const text of group?.querySelectorAll('text') ?? []) observer.observe(text)
    return () => observer.disconnect()
  }, [drawn, count])
  return {refs, widths}
}

/** A value as the comparison tells it apart and as its revision alone writes it, which a held pane writes as told. */
const toldValue = (told: string, alone: string | undefined, held: boolean) => ({told, alone: held ? told : (alone ?? told)})

/**
 * The card's header metrics, each ending at its slot's right edge, the last at the card's right text inset (see
 * `placeMetrics`): the unit and icon hold still as the value changes with the card's own step. A changed value
 * crossfades through its texts (`toldApartFades`) as far as its change is shown (`told`), so wherever nothing is
 * highlighted, as at Before and After, it reads as that revision alone writes it; a held pane shows its side's value as
 * the comparison tells the two apart.
 */
export function HeaderMetrics({
  text,
  diff,
  local,
  told = 0,
}: {
  text: CardLinesLayout
  diff: boolean
  local: number
  /** How far changed values are written as told apart (`toldShare`). */
  told?: number
}) {
  const {metrics, textRight, kindY} = text
  const held = useHeldPane() !== undefined
  const {refs, widths} = useMeasuredWidths(metrics.slots, diff, held)
  const placed = placeMetrics(metrics.slots, textRight + metrics.reserve, widths)
  return placed.map(({slot: {key, was, now, wasAlone, nowAlone, unit, glyph, changed, neutral}, textRight: x, glyphX}, index) => {
    const both = was !== undefined && now !== undefined
    const changing = changed && diff
    const fade = now === undefined ? 1 - local : local
    const suffix = ` ${unit}`
    const fades =
      both && changed && !diff ? toldApartFades(toldValue(was, wasAlone, held), toldValue(now, nowAlone, held), local, told) : []
    // Any other value, as its revision alone writes it; a held pane writes it as the comparison does.
    const single = held ? (now ?? was) : (nowAlone ?? wasAlone)
    return (
      <g
        key={key}
        ref={group => {
          refs.current[index] = group
        }}
        data-card-metric={unit}
        opacity={changed && !diff && !both ? fade : 1}
      >
        {glyph && <CardIconGlyph name={glyph} x={glyphX} baseline={kindY} />}
        {fades.length ? (
          fades.map(({text: value, opacity}, at) => (
            // A value's texts are its stages, which never reorder between frames.
            <text key={`stage-${String(at)}`} className="node-detail" x={x} y={kindY} textAnchor="end" opacity={opacity}>
              {value}
              {suffix}
            </text>
          ))
        ) : (
          <text className="node-detail" x={x} y={kindY} textAnchor="end">
            {changing && was !== undefined && <tspan {...(neutral ? {} : {className: 'pk-svg-was', ...changedValue})}>{was}</tspan>}
            {changing && both && <tspan className="pk-svg-arrow">{transitionArrow}</tspan>}
            {changing && now !== undefined && <tspan {...(neutral ? {} : {className: 'pk-svg-now', ...changedValue})}>{now}</tspan>}
            {!changing && (diff ? (now ?? was) : single)}
            {suffix}
          </text>
        )}
      </g>
    )
  })
}
