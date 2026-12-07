// A card's icon before its kind line (see `GraphCanvasProps.icon`), and a boundary's before its heading.
import {createElement} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {cardIconMetrics, cardIconNode, isLucideCardIconName, rowIcons, type CardIconName} from '../../card-icons.js'
import type {TransitionNode} from '../../graph-transition.js'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {SvgIcon} from '../icons.js'

/**
 * How far above a 12px line's baseline an icon's middle sits: midway between the middle of its capitals (Projector
 * Sans's are 0.729 em) and of its lowercase letters (0.534 em), as a title's icon is (`pk-group-icon`), since an icon
 * set on the capitals alone looks high beside a mixed-case word.
 */
const capMiddle = 3.8

/**
 * One icon, drawn in `currentColor` (the muted text color, `.node-icon`), its glyph's left edge at `x` and its middle on
 * the cap height of the text whose baseline is `baseline`: a subject from the host's icon token (`SvgIcon`), so it is the
 * icon that name draws everywhere else, or a Lucide icon with Lucide's own strokes.
 */
export function CardIconGlyph({name, x, baseline, opacity = 1}: {name: CardIconName; x: number; baseline: number; opacity?: number}) {
  const {size, ink} = cardIconMetrics
  const top = baseline - capMiddle - size / 2
  if (!isLucideCardIconName(name)) {
    return (
      <g className="node-icon" data-card-icon={name} aria-hidden="true" opacity={opacity}>
        <SvgIcon name={name} x={x - ink} y={top} size={size} />
      </g>
    )
  }
  return (
    <g
      className="node-icon"
      data-card-icon={name}
      aria-hidden="true"
      transform={`translate(${x - ink} ${top}) scale(${size / 24})`}
      opacity={opacity}
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {keyed(cardIconNode(name), ([tag, attributes]) => `${tag}${JSON.stringify(attributes)}`).map(([key, [tag, attributes]]) =>
        createElement(tag, {key, ...attributes}),
      )}
    </g>
  )
}

/**
 * A card's or boundary's icon: the shown revision's, crossfading with the card's own step when it changes (one
 * revision's icon fades out as the other's fades in). The diff shows the After revision's (a removed card's Before),
 * its change listed with the card's other field changes.
 */
export function CardIcon(props: {
  node: TransitionNode
  icon: ((entity: Entity) => string | undefined) | undefined
  diff: boolean
  x: number
  baseline: number
}) {
  const {node, x, baseline} = props
  const [before, after] = rowIcons(node, props.icon)
  if (props.diff || !node.before || !node.after || before === after) {
    const shown = after ?? before
    return shown ? <CardIconGlyph name={shown} x={x} baseline={baseline} /> : null
  }
  return (
    <>
      {before && node.local < 0.999 && <CardIconGlyph key="before" name={before} x={x} baseline={baseline} opacity={1 - node.local} />}
      {after && node.local > 0.001 && <CardIconGlyph key="after" name={after} x={x} baseline={baseline} opacity={node.local} />}
    </>
  )
}
