import {useId} from 'react'
import {classifyChange} from '../../emphasis.js'
import {isDrawn} from '../../policy/emphasis.js'
import {identifier, keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {bandMetrics as m, cardIconMetrics, cardTextMetrics, svgMethodMetrics} from '../../constants.js'
import {capMiddle} from '../../constants/react.js'
import {svgMethodWidth} from '../../card-method.js'
import type {layoutBand} from '../../graph-canvas/band.js'
import type {TransitionNode} from '../../graph-transition.js'
import type {Drawing} from './drawing.js'
import {revisionMix} from './revision-mix.js'
import {CardIconGlyph} from './card-icon.js'
import {SvgHttpMethod} from './svg-http-method.js'
import {chipEdge, discStackGap} from '../../constants/chips.js'

// Octicons mark-github-16, MIT (see LICENSE).
const github =
  'M6.766 11.328c-2.063-.25-3.516-1.734-3.516-3.656 0-.781.281-1.625.75-2.188-.203-.515-.172-1.609.063-2.062.625-.078 1.468.25 1.968.703.594-.187 1.219-.281 1.985-.281.765 0 1.39.094 1.953.265.484-.437 1.344-.765 1.969-.687.218.422.25 1.515.046 2.047.5.593.766 1.39.766 2.203' +
  ' 0 1.922-1.453 3.375-3.547 3.64.531.344.89 1.094.89 1.954v1.625c0 .468.391.734.86.547C13.781 14.359 16 11.53 16 8.03 16 3.61 12.406 0 7.984 0 3.563 0 0 3.61 0 8.031a7.88 7.88 0 0 0 5.172 7.422c.422.156.828-.125.828-.547v-1.25' +
  'c-.219.094-.5.156-.75.156-1.031 0-1.64-.562-2.078-1.609-.172-.422-.36-.672-.719-.719-.187-.015-.25-.093-.25-.187 0-.188.313-.328.625-.328.453 0 .844.281 1.25.86.313.452.64.655 1.031.655s.641-.14 1-.5c.266-.265.47-.5.657-.656'

type Lines = ReturnType<typeof layoutBand>['lines']

/**
 * A row's glyph discs, each a chip (surface-chips.css): a fill and a hairline inside its edge. Each overlaps the next by
 * `disc - stride`, and is cut away under the one in front of it with a clear ring (`discStackGap`), so their translucent
 * fills never stack.
 */
function GlyphStack({discs}: {discs: NonNullable<Lines[number]['discs']>}) {
  const offset = (m.disc - m.glyph) / 2
  const stack = useId().replaceAll(/[^\w-]/gu, '')
  const cut = (index: number) => `${stack}-disc-${index}`
  // In each disc's own user space (it is translated along the row): the one in front of it, a gap wider, cut away.
  const cuts = discs.slice(0, -1).map((_, index) => (
    <mask key={cut(index)} id={cut(index)} maskUnits="userSpaceOnUse" x={0} y={0} width={m.disc} height={m.disc}>
      <rect width={m.disc} height={m.disc} fill="white" />
      <circle cx={m.stride + m.disc / 2} cy={m.disc / 2} r={m.disc / 2 + discStackGap} fill="black" />
    </mask>
  ))
  const stacked = keyed(discs, disc => disc.name).map(([key, disc], index) => {
    const label = [disc.mark, disc.name].filter(Boolean).join(' ')
    const covered = index < discs.length - 1
    return (
      <g
        key={key}
        className="node-disc"
        transform={`translate(${index * m.stride} 0)`}
        role="img"
        aria-label={label}
        data-change={disc.mark}
        {...(covered ? {mask: `url(#${cut(index)})`} : {})}
      >
        <title>{label}</title>
        <circle className="pk-svg-chip-fill" cx={m.disc / 2} cy={m.disc / 2} r={m.disc / 2} />
        <circle className="pk-svg-chip-edge" cx={m.disc / 2} cy={m.disc / 2} r={(m.disc - chipEdge) / 2} strokeWidth={chipEdge} />
        <g transform={`translate(${offset} ${offset})`}>
          {disc.icon === 'github' ? (
            <svg width={m.glyph} height={m.glyph} viewBox="0 0 16 16" aria-hidden="true">
              <path fill="currentColor" d={github} />
            </svg>
          ) : (
            <g transform={`scale(${m.glyph / cardIconMetrics.size})`}>
              <CardIconGlyph name={disc.icon} x={cardIconMetrics.ink} baseline={cardIconMetrics.size / 2 + capMiddle} />
            </g>
          )}
        </g>
      </g>
    )
  })
  return (
    <>
      {cuts.length > 0 && <defs>{cuts}</defs>}
      {stacked}
    </>
  )
}

function BandRows({lines, opacity, textScale}: {lines: Lines; opacity: number; textScale: number}) {
  if (!opacity) return null
  const baseline = m.row / 2 + capMiddle
  return (
    <g opacity={opacity}>
      {keyed(lines, line => line.label).map(([key, line]) => {
        const discs = line.discs ? m.disc + (line.discs.length - 1) * m.stride + m.labelGap : 0
        // A request method's pill leads its text (`SvgHttpMethod`), as `layoutBand` made room for it.
        const pill = line.method === undefined ? 0 : svgMethodWidth(line.method, textScale) + svgMethodMetrics.gap
        const space = discs + pill
        return (
          <g key={key} transform={`translate(${line.x + m.leading} ${line.y})`}>
            {line.icon && (
              <g>
                <title>{line.label}</title>
                <CardIconGlyph name={line.icon} x={-m.leading} baseline={baseline} />
              </g>
            )}
            {line.discs && <GlyphStack discs={line.discs} />}
            {line.method !== undefined && (
              <SvgHttpMethod method={line.method} x={discs} baseline={baseline} change={line.mark} textScale={textScale} />
            )}
            {line.text && (
              <text
                x={space}
                y={baseline}
                data-change={line.mark}
                className={line.note ? 'node-note' : ''}
                {...(line.note || line.discs ? {} : identifier)}
              >
                {(line.details !== undefined || line.text !== line.whole) && <title>{line.details ?? line.whole}</title>}
                {line.text}
              </text>
            )}
          </g>
        )
      })}
    </g>
  )
}

/** Paint inside the rim, keeping its corners and the footer rule clear. */
export function CardSection({node, drawing}: {node: TransitionNode; drawing: Drawing}) {
  const {props, diff, stroke, inset} = drawing
  const section = props.sections?.get(node.id)
  if (!section) return null
  const {before, after, height} = section
  const emphasis = props.emphasis(node)
  const rim = stroke / 2 + 2 * inset * emphasis
  const id = `pk-section-${node.width}-${node.height}-${rim}`.replaceAll('.', '_')
  const left = -node.width / 2
  const reserved = section.footer
  const top = node.height / 2 - reserved - height
  const fillHeight = isDrawn(emphasis) ? height - stroke / 2 : height + reserved
  let mix = revisionMix(node, props.progress)
  if (diff || !node.before) mix = 1
  else if (!node.after) mix = 0
  return (
    <g className="node-section">
      <clipPath id={id}>
        <rect
          className="node-card-shape"
          x={left + rim}
          y={-node.height / 2 + rim}
          width={node.width - 2 * rim}
          height={node.height - 2 * rim}
        />
      </clipPath>
      <g clipPath={`url(#${id})`}>
        <rect className={`node-section-fill ${classifyChange(node)}`} x={left} y={top} width={node.width} height={fillHeight} />
        <line x1={left} x2={-left} y1={top} y2={top} />
      </g>
      <g transform={`translate(${left + cardTextMetrics.inset} ${top})`}>
        <BandRows lines={before.lines} opacity={1 - mix} textScale={props.textScale} />
        <BandRows lines={after.lines} opacity={mix} textScale={props.textScale} />
      </g>
    </g>
  )
}
