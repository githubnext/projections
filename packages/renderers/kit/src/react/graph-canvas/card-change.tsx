// A card's change marks in a comparison: its tinted fill and change edge, and its status footer band.
import {cardTextMetrics} from '../../card-text.js'
import {SvgChangeStatus} from '../components.js'
import type {ChangeClassification, StatusFit, StatusPart} from '../../emphasis.js'
import {cardFooterHeight} from '../../layout.js'
import {surfaceMark} from '../../surfaces.js'
import {pathPrecision, bandMetrics} from '../../constants.js'
import {cardCornerRadius, statusBaselineLift} from '../../constants/react.js'
import {isDrawn} from '../../policy/emphasis.js'
import {statusExplanation} from '../../svg-status.js'
import {statusFooterHeight} from './card-growth.js'
export {cardCornerRadius} from '../../constants/react.js'

/**
 * The attributes of a card's plain border (its surface's stroke) under its change marks: a removed card's edge is
 * dashed, and its gaps show the card's surface, so the plain border fades out as the dashed edge fades in rather than
 * showing between its dashes. Other changes draw a solid edge over it, and keep it. An attribute, not a style, so a
 * card that stops fading leaves no trace in its markup.
 */
export function plainBorderProps(classification: ChangeClassification | undefined, emphasis: number): {strokeOpacity?: number} {
  return classification === 'removed' && isDrawn(emphasis) ? {strokeOpacity: 1 - Math.min(1, emphasis)} : {}
}

/**
 * A changed card's marks, as every kit card draws them: the card filled with its change's soft hue under a strong
 * edge of the same hue (inset by `inset`, see `emphasisInset`, with its radius less the inset, so it is concentric with
 * the card's border), and a footer band `footer` tall across its bottom, ruled off from the body, holding the status
 * words centred (see `SvgChangeStatus`), each marked as its band for the renderer checks (`surfaceMark`). The band is clipped to the card's shape (`node-card-shape`, rounded as the
 * card's surface is), so its corners follow the card's, and the edge is drawn again over it, so the band never covers
 * the border or pokes outside its corners. Draw it over the card's surface (its stroke given `plainBorderProps`) and under its text;
 * everything fades with `emphasis`, and nothing is drawn at zero. `fill: false` leaves the body's fill to the
 * caller, for a card whose parts tint their own slices of it.
 *
 * The box is in card units: `x` and `y` are its top-left corner.
 */
export function CardChangeMarks({
  change,
  classification,
  parts,
  emphasis,
  x,
  y,
  width,
  height,
  inset,
  footer = cardFooterHeight,
  fill = true,
  fit,
  lines,
}: {
  /** What the status words describe. */
  change: Parameters<typeof SvgChangeStatus>[0]['change']
  /** The hue the marks take: the change's own (`classifyChange`), or another a card chooses for what it shows. */
  classification: ChangeClassification
  /** The domain's own status words (see `StatusPart`); the generic ones otherwise. */
  parts?: readonly StatusPart[] | undefined
  emphasis: number
  x: number
  y: number
  width: number
  height: number
  /** How far the change edge is inset, so its outer edge is the plain border's (see `emphasisInset`). */
  inset: number
  footer?: number | undefined
  fill?: boolean
  /** How the status holds an explanation wider than the card (`StatusFit`); cut short by default. */
  fit?: StatusFit | undefined
  /** The lines a fitting status's explanation may take (`DiffCardText.statusLines`): one by default. */
  lines?: number | undefined
}) {
  if (!isDrawn(emphasis) || footer === 0) return null
  // Named by its geometry, not by render order (`useId`), so a frame's markup is the same however it was reached. Cards
  // of one size share it: a clip path is in the user space of what uses it, so theirs are the same shape.
  const shape = `pk-card-shape-${[x, y, width, height].map(value => String(Math.round(value * pathPrecision) / pathPrecision).replaceAll(/[^0-9-]/gu, '_')).join('-')}`
  const bottom = y + height
  const available = width - 2 * cardTextMetrics.footerInset
  const fitted = fit === 'fit' && statusExplanation(parts) !== undefined
  const explains = !fitted && parts?.some(part => part.explainsChange) === true
  const room = explains ? Math.min(available, bandMetrics.width - 2 * cardTextMetrics.inset) : available
  const rule = bottom - footer
  // A footer shorter than its status needs (growing in, during playback) shows only what it has grown to.
  const reveal = footer < statusFooterHeight(fitted ? lines : 1) ? `${shape}-footer-${footer}` : undefined
  const edge = {x: x + inset, y: y + inset, width: width - 2 * inset, height: height - 2 * inset, rx: Math.max(0, cardCornerRadius - inset)}
  return (
    <>
      {fill && <rect className={`node-emphasis ${classification}`} data-projections-edge="" {...edge} opacity={emphasis} />}
      <clipPath id={shape}>
        <rect className="node-card-shape" x={x} y={y} width={width} height={height} rx={cardCornerRadius} />
      </clipPath>
      <rect
        className={`node-footer-band ${classification}`}
        {...surfaceMark('band')}
        x={x}
        y={rule}
        width={width}
        height={footer}
        clipPath={`url(#${shape})`}
        opacity={emphasis}
      />
      <line
        className={`node-footer-rule ${classification}`}
        {...surfaceMark('band')}
        x1={x}
        x2={x + width}
        y1={rule}
        y2={rule}
        opacity={emphasis}
      />
      <rect
        className={`node-emphasis node-emphasis-edge ${classification}`}
        data-projections-edge=""
        {...edge}
        opacity={emphasis}
        style={{fill: 'none'}}
      />
      {reveal && (
        <clipPath id={reveal}>
          <rect x={x} y={rule} width={width} height={footer} />
        </clipPath>
      )}
      <g className="node-status" {...surfaceMark('band')} clipPath={reveal ? `url(#${reveal})` : undefined}>
        {/* Centred in its band, at every size the card is drawn, and cut short only when wider than it. */}
        <SvgChangeStatus
          change={change}
          emphasis={emphasis}
          parts={parts}
          x={x + width / 2}
          y={bottom - statusBaselineLift}
          anchor="middle"
          room={room}
          lines={fitted ? (lines ?? 1) : undefined}
        />
      </g>
    </>
  )
}
