// A request method's pill in an SVG card (`SvgHttpMethod`), as `HttpMethod` draws one in HTML.
import {changedValue, identifier} from '@githubnext/projections-renderer-sdk/presentation'
import {svgMethodMetrics as m} from '../../constants.js'
import {capMiddle} from '../../constants/react.js'
import {chipEdge} from '../../constants/chips.js'
import {leadsWithMethod, svgMethodWidth} from '../../card-method.js'
import {changeArrowGlyph, changeArrowPaths} from '../../change-arrow.js'
import type {DiffCardLine} from '../../diff-card/metrics.js'
import {useHeldPane} from '../shell/frame.js'

export {leadsWithMethod}

/**
 * A request method in a pill, its left edge at `x` and centred on the capitals of the line whose baseline is `baseline`,
 * as a route's card title or a card's **Runs in** row leads with it. The path that follows starts `methodRoom`
 * characters on (`methodLabel` measures a route's label with that room). A chip, as `HttpMethod` is: a fill in the hue of
 * the card or band under it and a hairline inside its edge (surface-chips.css). Its method is never in its item's
 * change hue: in a removed card or row (`change`, or the card's own `data-change`) it follows the text around it, its
 * method struck through and muted on a struck chip's lighter fill. A changed method's old or new pill (`replaced`) is a
 * change pill instead, as `HttpMethod` draws one: the change's soft fill and edge, the old one's method struck through.
 */
export function SvgHttpMethod({
  method,
  x,
  baseline,
  change,
  replaced,
  textScale = 1,
  opacity,
}: {
  method: string
  x: number
  baseline: number
  /** Its opacity while it crossfades (a card's old and new label), on the pill's own elements. */
  opacity?: number | undefined
  /** The change of the row it leads, when the row marks its own (a card band's item). */
  change?: 'added' | 'removed' | undefined
  /** A changed method's old (`removed`) or new (`added`) pill, drawn as a change pill. */
  replaced?: 'added' | 'removed' | undefined
  textScale?: number
}) {
  // Wholly faded out (a relabeled card's other title at an endpoint), it isn't drawn: an empty group would still be read.
  if (opacity === 0) return null
  const width = svgMethodWidth(method, textScale)
  const top = pillTop(baseline, textScale)
  const faded = opacity === undefined ? {} : {opacity}
  const mark = replaced ?? change
  return (
    <g
      className="pk-svg-http-verb"
      data-method={method}
      {...(mark ? {'data-change': mark} : {})}
      {...(replaced ? {'data-replaced': ''} : {})}
    >
      <rect className="pk-svg-chip-fill" x={x} y={top} width={width} height={m.height} {...faded} />
      <rect
        className="pk-svg-chip-edge"
        x={x + chipEdge / 2}
        y={top + chipEdge / 2}
        width={width - chipEdge}
        height={m.height - chipEdge}
        strokeWidth={chipEdge}
        {...faded}
      />
      <text x={x + width / 2} y={baseline} textAnchor="middle" {...identifier} {...faded}>
        {method}
      </text>
    </g>
  )
}

/**
 * A pill's top for the line whose baseline is `baseline`: its edges on whole units, its middle as near the capitals' as
 * that allows. Its height is a line's, in card units like every line pitch, whatever the text size: only its width
 * follows the text.
 */
function pillTop(baseline: number, textScale: number): number {
  return Math.round(baseline - capMiddle * textScale - m.height / 2)
}

/**
 * A method that changed, as `HttpMethod` draws one with `was`: the old method's change pill (struck through), the kit's
 * change arrow and the new method's change pill, a gap (`svgMethodMetrics.gap`) between each, from `x` on the line whose
 * baseline is `baseline`; `changedMethodRoom` measures the room. Marked as a changed value, as `SvgValueChange` is, so
 * the `changes-shown` check finds the change. A held pane shows its own side's method alone.
 */
export function SvgHttpMethodChange({
  was,
  method,
  x,
  baseline,
  textScale = 1,
}: {
  was: string
  method: string
  x: number
  baseline: number
  textScale?: number
}) {
  const pane = useHeldPane()
  if (pane) return <SvgHttpMethod method={pane === 'before' ? was : method} x={x} baseline={baseline} textScale={textScale} />
  const arrow = x + svgMethodWidth(was, textScale) + m.gap
  // The arrow's shaft on the pills' middle, its one-unit stroke on a half unit, as `ChangeArrow` stands it.
  const shaft = pillTop(baseline, textScale) + Math.round(m.height / 2 - changeArrowGlyph.centre) + changeArrowGlyph.centre
  const paths = changeArrowPaths(arrow, shaft)
  return (
    <g className="pk-svg-http-verb-change" {...changedValue}>
      <SvgHttpMethod method={was} x={x} baseline={baseline} textScale={textScale} replaced="removed" />
      <g className="pk-svg-change-arrow" aria-hidden="true">
        <path d={paths.shaft} />
        <path d={paths.head} />
      </g>
      <SvgHttpMethod
        method={method}
        x={arrow + changeArrowGlyph.width + m.gap}
        baseline={baseline}
        textScale={textScale}
        replaced="added"
      />
    </g>
  )
}

/**
 * The pills a diff card's label line leads with (`DiffCardLine.method`): a changed method's old and new, one pill as a
 * change pill (a relabeled route's old or new line whose method differs), or its own pill, which follows a struck
 * (`struck`, a relabeled route's old) line, muted on a struck chip's fill.
 */
export function DiffLineMethod({
  method,
  x,
  baseline,
  struck,
}: {
  method: NonNullable<DiffCardLine['method']>
  x: number
  baseline: number
  struck: boolean
}) {
  if (method.was !== undefined) {
    return <SvgHttpMethodChange was={method.was} method={method.name} x={x} baseline={baseline} textScale={method.textScale} />
  }
  return (
    <SvgHttpMethod
      method={method.name}
      x={x}
      baseline={baseline}
      textScale={method.textScale}
      replaced={method.replaced}
      change={struck ? 'removed' : undefined}
    />
  )
}

/** A label's lines as they read whole: where its first line leads with the method's pill room, the method, a space, then the rest. */
export function withoutMethod(lines: readonly string[], method: string | undefined): string[] {
  if (!leadsWithMethod(lines, method)) return [...lines]
  const [first = '', ...rest] = lines
  return [`${method} ${first.slice(method.length).trimStart()}`, ...rest]
}

/** The pill of the method a label's first line leads with (`SvgHttpMethod`), or nothing. */
export function MethodPill({
  lines,
  method,
  x,
  y,
  textScale,
  opacity,
}: {
  lines: readonly string[]
  method: string | undefined
  x: number
  y: number
  textScale: number
  opacity?: number | undefined
}) {
  if (!leadsWithMethod(lines, method)) return null
  return <SvgHttpMethod method={method} x={x} baseline={y} textScale={textScale} opacity={opacity} />
}
