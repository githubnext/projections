import {changedValue} from '@githubnext/projections-renderer-sdk/presentation'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {transitionArrow} from '../../diff-card/transition.js'
import {cardIconRoom} from '../../card-icons.js'
import {CardIconGlyph} from './card-icon.js'
import type {CardLinesLayout} from './card-lines.js'

/** Describe exactly the numbers on the card, including transitions the field list leaves out. */
export function metricWords({slots}: CardLinesLayout['metrics'], diff: boolean, local: number): string {
  return slots
    .map(({was, now, changed, unit}) => {
      if (diff && changed) return `, ${was ?? 'absent'} to ${now ?? 'absent'} ${unit}`
      const value = changed && !showsAfter(local) ? was : now
      const displayed = changed ? value : (now ?? was)
      return displayed === undefined ? '' : `, ${displayed} ${unit}`
    })
    .join('')
}

/** The unit and icon hold still as the value changes with the card's own step. */
export function HeaderMetrics({text, diff, local}: {text: CardLinesLayout; diff: boolean; local: number}) {
  const {metrics, textRight, kindY} = text
  const right = textRight + metrics.reserve
  return metrics.slots.map(({key, was, now, unit, glyph, changed, neutral, start, end}) => {
    const x = glyph ? right - start + cardIconRoom : right - end
    const anchor = glyph ? 'start' : 'end'
    const both = was !== undefined && now !== undefined
    const changing = changed && diff
    const fade = now === undefined ? 1 - local : local
    const suffix = ` ${unit}`
    return (
      <g key={key} data-card-metric={unit} opacity={changed && !diff && !both ? fade : 1}>
        {glyph && <CardIconGlyph name={glyph} x={right - start} baseline={kindY} />}
        {changed && both && !diff ? (
          <>
            <text className="node-detail" x={x} y={kindY} textAnchor={anchor} opacity={1 - local}>
              {was}
              {suffix}
            </text>
            <text className="node-detail" x={x} y={kindY} textAnchor={anchor} opacity={local}>
              {now}
              {suffix}
            </text>
          </>
        ) : (
          <text className="node-detail" x={x} y={kindY} textAnchor={anchor}>
            {changing && was !== undefined && <tspan {...(neutral ? {} : {className: 'pk-svg-was', ...changedValue})}>{was}</tspan>}
            {changing && both && <tspan className="pk-svg-arrow">{transitionArrow}</tspan>}
            {changing && now !== undefined && <tspan {...(neutral ? {} : {className: 'pk-svg-now', ...changedValue})}>{now}</tspan>}
            {!changing && (now ?? was)}
            {suffix}
          </text>
        )}
      </g>
    )
  })
}
