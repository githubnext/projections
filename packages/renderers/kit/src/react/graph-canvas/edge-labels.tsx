// Edge labels as drawn (#739): pills on their routes, and a note under a drawing whose labels didn't all fit.
import {labelText, type EdgeLabel, type EdgeLabelPart} from '../../graph-canvas/edge-labels.js'
import type {PlacedEdgeLabel} from '../../graph-canvas/edge-label-placement.js'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {edgeLabelMetrics} from '../../constants/react.js'
import {changeTextFill} from '../../emphasis.js'
import {useLayoutEffect, useRef, type RefObject} from 'react'
import {filteredAttribute} from '@githubnext/projections-renderer-sdk/interactions'

/** A part's paint: muted text by its class, or its change hue blended in by its emphasis (`changeTextFill`). */
function partFill(part: EdgeLabelPart): {fill: string} | undefined {
  if (part.tone === 'muted') return undefined
  return {fill: changeTextFill(part.tone, part.emphasis)}
}

/**
 * The placed labels (`placeEdgeLabels`), over the routes: each a pill on the stage's color, so its line breaks around
 * it, with its text muted or in its relationship's change hue as strongly as its arrow is highlighted. Each fades with
 * the relationship that carries it (`opacityOf`), so a label is never more present than its line. The layer takes no
 * pointer events: a click or hover on a label reaches the relationship's line under it.
 */
export function EdgeLabelLayer({
  placed,
  opacityOf,
  recedes,
}: {
  placed: readonly PlacedEdgeLabel[]
  opacityOf: (key: string) => number
  /** Whether the arrow carrying a label recedes outside the focus (GraphCanvas `focus`, `linkRecedes`): its pill does too. */
  recedes: (key: string) => boolean
}) {
  const layer = useRef<SVGGElement>(null)
  useFilteredWithArrows(layer)
  if (!placed.length) return null
  return (
    <g ref={layer} className="pk-edge-labels" aria-hidden="true">
      {placed.map(({label, box, centre}) => (
        <g
          key={label.key}
          className={`pk-edge-label${recedes(label.key) ? ' receded' : ''}`}
          opacity={opacityOf(label.key)}
          data-edge-label-of={label.key}
          data-edge-label-centre={`${centre.x},${centre.y}`}
        >
          <title>{labelText(label)}</title>
          <rect className="pk-edge-label-back" x={box.x} y={box.y} width={box.width} height={box.height} rx={box.height / 2} />
          <text
            className="pk-edge-label-text"
            x={box.x + box.width / 2}
            y={box.y + box.height / 2 + (edgeLabelMetrics.baseline * box.height) / edgeLabelMetrics.height}
            textAnchor="middle"
          >
            {keyed(label.parts, part => part.text).map(([key, part]) => (
              <tspan key={key} className={`pk-edge-label-${part.tone}`} style={partFill(part)}>
                {part.text}
              </tspan>
            ))}
          </text>
        </g>
      ))}
    </g>
  )
}

/**
 * Each pill recedes with its arrow: the host's filter and find mark the arrow (`data-projections-filtered`, which the
 * SDK sets on entity elements, the arrow kept while any relationship it draws matches), and its pill, which isn't one,
 * takes the same mark, kept in step as the marks change.
 */
function useFilteredWithArrows(layer: RefObject<SVGGElement | null>): void {
  useLayoutEffect(() => {
    const element = layer.current
    const svg = element?.ownerSVGElement
    if (!element || !svg) return undefined
    const sync = () => {
      for (const pill of element.querySelectorAll('[data-edge-label-of]')) {
        const arrow = svg.querySelector(`.graph-link[data-edge-key="${CSS.escape(pill.getAttribute('data-edge-label-of') ?? '')}"]`)
        const filtered = arrow?.hasAttribute(filteredAttribute) ?? false
        if (filtered !== pill.hasAttribute(filteredAttribute)) pill.toggleAttribute(filteredAttribute, filtered)
      }
    }
    sync()
    const observer = new MutationObserver(sync)
    observer.observe(svg, {subtree: true, attributes: true, attributeFilter: [filteredAttribute]})
    return () => observer.disconnect()
  })
}

/**
 * The note under a drawing some of whose labels had no room: how many, which their relationships' tooltips name. With
 * `reserved` (an animated drawing that labels any pair, where labels come and go as it plays), its band is kept, hidden,
 * while it has nothing to say, so the stage never resizes as it plays.
 */
export function EdgeLabelNote({hidden, reserved}: {hidden: readonly EdgeLabel[]; reserved: boolean}) {
  const count = hidden.length
  if (!count && !reserved) return null
  if (!count) {
    return (
      <div className="pk-edge-label-note graph-notice-reserved" aria-hidden="true">
        {noRoomNote(1)}
      </div>
    )
  }
  return (
    <div
      className="pk-edge-label-note"
      role="note"
      title={noRoomNote(count)}
      data-edge-labels-hidden={hidden.map(label => label.key).join(' ')}
    >
      {noRoomNote(count)}
    </div>
  )
}

/** What the note says of `count` labels that had no room. */
function noRoomNote(count: number): string {
  return `${count} edge ${count === 1 ? 'label' : 'labels'} had no room: hover an edge for its kinds.`
}
