// The graph's lines, cards and line ends in paint order: each card at one depth with its links.
import type {ReactNode} from 'react'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import type {Point} from '../../edge-arrows.js'
import type {TransitionNode} from '../../graph-transition.js'
import type {Drawing} from './drawing.js'
import {EntityCard} from './entity-card.js'
import {EdgeOrigins} from './edge-origins.js'
import {Arrowheads, linkRecedes, RaisedLink, raisedLinks, type DrawnLink} from './graph-link.js'
import {GroupLabels} from './group-node.js'
import {drawnFace, linkDepths, stackedLayers} from '../../graph-canvas/link-depth.js'

export interface StackedDrawingProps {
  /** The cards drawn, boundaries left out, in the frame's order: the order they're painted in. */
  cards: readonly TransitionNode[]
  links: readonly DrawnLink[]
  drawing: Drawing
  /** The relationships under the pointer or keyboard focus, by key. */
  hot: ReadonlySet<string>
  /** The frame's junctions, where a run of relationships meets (see `Arrowheads`). */
  junctions: readonly Point[]
  /** The junctions drawn: those in view. */
  shownJunctions: readonly Point[]
  /** The boundaries drawn, whose headings go over the lines that cross them. */
  groups: readonly TransitionNode[]
  /** The boundaries holding changes. */
  holding: ReadonlySet<string>
  /** Draws one relationship's line, keyed by its edge, tucked under `tucked` (see `linkDepths`). */
  drawLink: (link: DrawnLink, tucked: readonly TransitionNode[]) => ReactNode
}

/**
 * One keyed list, so a card or line keeps its element as a move starts or ends, each card at one depth with its links
 * (see `stackedLayers`): whatever a renderer on the kit's canvas draws, a card covers everything on the cards under it,
 * its links included, while cards overlap in a move.
 */
export function StackedDrawing(props: StackedDrawingProps) {
  const {drawing, hot} = props
  // The heads of `headed` relationships and the origins of `started` ones, keyed by `layer`.
  const ends = (headed: readonly DrawnLink[], started: readonly DrawnLink[], layer: string) => [
    <Arrowheads key={`heads ${layer}`} links={headed} drawing={drawing} junctions={props.junctions} hot={hot} />,
    <EdgeOrigins
      key={`origins ${layer}`}
      edges={started.map(link => ({
        key: link.edge.key,
        id: drawing.props.synthetic?.(link.edge.id) ? undefined : link.edge.id,
        start: link.arrow.start,
        opacity: link.edge.opacity,
        stroke: link.paint.stroke,
        hot: hot.has(link.edge.key),
        receded: linkRecedes(link, drawing),
      }))}
    />,
  ]
  // Over the lines that stay and under the cards: the hot lines raised, the junctions, and boundaries' headings.
  const marks = [
    <g key="raised links" className="graph-links-raised" aria-hidden="true">
      {raisedLinks(props.links, drawing, hot).map(link => (
        <RaisedLink key={link.edge.key} link={link} drawing={drawing} hot={hot.has(link.edge.key)} />
      ))}
    </g>,
    ...keyed(props.shownJunctions, point => `${point.x},${point.y}`).map(([key, point]) => (
      <circle key={`junction ${key}`} className="graph-junction" cx={point.x} cy={point.y} r="2.5" aria-hidden="true" />
    )),
    <GroupLabels key="group labels" groups={props.groups} drawing={drawing} holding={props.holding} />,
  ]
  const drawn: ReactNode[] = []
  const depths = linkDepths(
    props.cards.map(drawnFace),
    props.links.map(link => ({fromId: link.edge.fromId, toId: link.edge.toId, shaft: link.arrow.shaft})),
  )
  const byId = new Map(props.cards.map(node => [node.id, node]))
  for (const layer of stackedLayers(props.cards, props.links, depths)) {
    if (layer.kind === 'link')
      drawn.push(
        props.drawLink(
          layer.link,
          layer.tucked.flatMap(id => byId.get(id) ?? []),
        ),
      )
    else if (layer.kind === 'card') {
      drawn.push(<EntityCard key={`card ${layer.node.id}`} node={layer.node} drawing={drawing} />)
    } else if (layer.kind === 'ends') drawn.push(...ends(layer.headed, layer.started, layer.key))
    else drawn.push(...marks)
  }
  return <>{drawn}</>
}
