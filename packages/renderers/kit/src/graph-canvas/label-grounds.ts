// What a boundary's heading stands on: the stage, under the tint of each boundary round it, then its own.
import {classifyChange, mixedChange, type ChangeClassification} from '../emphasis.js'
import type {TransitionEdge, TransitionNode} from '../graph-transition.js'
import {isDrawn} from '../policy/emphasis.js'
import {boxOf, inside, type Box} from './holds-changes.js'

/** A boundary's change tint under a heading: its change's soft hue, as present as the boundary draws it. */
export interface LabelGround {
  /** The boundary whose tint it is. */
  of: string
  change: Exclude<ChangeClassification, 'unchanged'>
  opacity: number
}

const area = (box: Box) => (box.right - box.left) * (box.bottom - box.top)

/**
 * The tint a boundary fills itself with (`node-emphasis`), at its emphasis: none while it is unchanged or not
 * emphasized, or drawn neutral, holding changes (`holding`, see `boundariesHoldingChanges`) or changed two ways
 * (`mixedChange`).
 */
function tintOf(group: TransitionNode, emphasis: number, holding: ReadonlySet<string>): LabelGround | undefined {
  const change = classifyChange(group)
  if (change === 'unchanged' || !isDrawn(emphasis) || holding.has(group.id) || mixedChange(group)) return undefined
  return {of: group.id, change, opacity: emphasis}
}

/**
 * The tints under a boundary's heading, outermost first, each over the stage and the ones before it: every boundary
 * round it as present as it is drawn (its emphasis, faded with it), then its own (faded with the heading, which takes
 * the boundary's opacity). Painted in this order round the heading, its halo is the ground the boundaries draw there,
 * in light and dark, where a change hue may be translucent.
 */
export function labelGrounds(
  group: TransitionNode,
  groups: readonly TransitionNode[],
  emphasis: (row: TransitionNode | TransitionEdge) => number,
  holding: ReadonlySet<string>,
): LabelGround[] {
  const box = boxOf(group)
  const around = groups
    .filter(other => other.id !== group.id && area(boxOf(other)) > area(box) && inside(box, boxOf(other)))
    .toSorted((a, b) => area(boxOf(b)) - area(boxOf(a)))
  const grounds = around.flatMap(other => {
    const tint = tintOf(other, emphasis(other), holding)
    return tint ? [{...tint, opacity: tint.opacity * other.opacity}] : []
  })
  const own = tintOf(group, emphasis(group), holding)
  return own ? [...grounds, own] : grounds
}
