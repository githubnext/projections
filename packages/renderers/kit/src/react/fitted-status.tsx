// A status whose lone explanation fits its band (`StatusFit` `fit`): broken between words, never cut inside one.
import type {RefObject} from 'react'
import {changedValue} from '@githubnext/projections-renderer-sdk/presentation'
import type {StatusPart} from '../emphasis.js'
import {SvgIcon} from './icons.js'
import {surfaceMark} from '../surfaces.js'
import {isAnnounced} from '../policy/emphasis.js'
import {statusIconTop, svgIcon, svgIconGap, wordLines} from '../svg-status.js'
import {statusFitMetrics} from '../constants.js'

/**
 * A lone status part's explanation on at most `lines` lines no wider than `room`, broken between words at the drawn
 * font's widths (`wordLines`): its icon on the first line, as a one-line status has it, and every line starting after
 * the icon, the block centred on `x`. The last line the band holds is on `y`; fewer lines than it holds sit in its
 * middle. Only the last line can end in an ellipsis, after a whole word, and then the whole explanation is its tooltip.
 */
export function FittedStatus({
  part,
  lines,
  emphasis,
  x,
  y,
  room,
  width,
  band,
  word,
}: {
  part: StatusPart
  lines: number
  emphasis: number
  x: number
  y: number
  room: number | undefined
  width: (text: string) => number
  band: boolean
  word: RefObject<SVGTextElement | null>
}) {
  const lead = svgIcon + svgIconGap
  const drawn = room === undefined ? {lines: [part.label], cut: false} : wordLines(part.label, room - lead, lines, width)
  const first = y - (lines - 1) * statusFitMetrics.line + ((lines - drawn.lines.length) * statusFitMetrics.line) / 2
  const left = x - (lead + Math.max(...drawn.lines.map(width))) / 2
  return (
    <g
      className="pk-svg-status"
      opacity={Math.min(1, emphasis)}
      aria-hidden={!isAnnounced(emphasis)}
      {...surfaceMark(band ? 'band' : 'status')}
    >
      {drawn.cut && <title>{part.label}</title>}
      <g className={`pk-status-part ${part.status}`} data-change-status={part.status}>
        <SvgIcon name={part.icon} x={left} y={statusIconTop(first)} size={svgIcon} />
        {drawn.lines.map((text, index) => {
          const baseline = first + index * statusFitMetrics.line
          return (
            <text
              key={baseline}
              ref={index === 0 ? word : undefined}
              x={left + lead}
              y={baseline}
              {...(part.explainsChange ? changedValue : {})}
              data-projections-font={part.explainsChange ? 'text' : undefined}
            >
              {text}
            </text>
          )
        })}
      </g>
    </g>
  )
}
