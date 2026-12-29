// The graph's lines, cards and line ends in paint order, with what a view change carries elsewhere on top (decision 0114).
import type {ReactNode} from 'react'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import type {Point} from '../../edge-arrows.js'
import type {TransitionNode} from '../../graph-transition.js'
import type {Drawing} from './drawing.js'
import {EntityCard} from './entity-card.js'
import {EdgeOrigins} from './edge-origins.js'
import {Arrowheads, linkRecedes, RaisedLink, raisedLinks, type DrawnLink} from './graph-link.js'
import {GroupLabels} from './group-node.js'
import {stackedLayers} from './moving-cards.js'

export interface StackedDrawingProps {
  /** The cards drawn, boundaries left out, in the frame's order: moving ones last, in the order fixed for the move. */
  cards: readonly TransitionNode[]
  links: readonly DrawnLink[]
  /** The cards a view change carries elsewhere (`useViewChange`), drawn over the rest; none at rest. */
  moving: ReadonlySet<string>
  /** The cards a view change carries out of a fold's card or into one (`foldTravelers`). */
  folding: ReadonlySet<string>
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
  /** Draws one relationship's line, keyed by its edge. */
  drawLink: (link: DrawnLink) => ReactNode
}

/**
 * One keyed list, so a card or line keeps its element as a move starts or ends: the lines that stay, the marks over
 * them, the cards that stay and their lines' ends, then each card a view change carries elsewhere with its lines and
 * their ends over it (see `stackedLayers`).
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
  for (const layer of stackedLayers(props.cards, props.links, props.moving)) {
    if (layer.kind === 'link') drawn.push(props.drawLink(layer.link))
    else if (layer.kind === 'card') {
      drawn.push(
        <EntityCard key={`card ${layer.node.id}`} node={layer.node} drawing={drawing} foldTravel={props.folding.has(layer.node.id)} />,
      )
    } else if (layer.kind === 'ends') drawn.push(...ends(layer.headed, layer.started, layer.key))
    else drawn.push(...marks)
  }
  return <>{drawn}</>
}
