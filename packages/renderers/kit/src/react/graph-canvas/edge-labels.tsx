// Edge labels as drawn (#739): pills on their routes, and a note under a drawing whose labels didn't all fit.
import {labelText, type EdgeLabel, type EdgeLabelPart} from '../../graph-canvas/edge-labels.js'
import type {PlacedEdgeLabel} from '../../graph-canvas/edge-label-placement.js'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {edgeLabelMetrics} from '../../constants.js'
import {changeTextFill} from '../../emphasis.js'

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
export function EdgeLabelLayer({placed, opacityOf}: {placed: readonly PlacedEdgeLabel[]; opacityOf: (key: string) => number}) {
  if (!placed.length) return null
  return (
    <g className="pk-edge-labels" aria-hidden="true">
      {placed.map(({label, box, centre}) => (
        <g
          key={label.key}
          className="pk-edge-label"
          opacity={opacityOf(label.key)}
          data-edge-label-of={label.key}
          data-edge-label-centre={`${centre.x},${centre.y}`}
        >
          <title>{labelText(label)}</title>
          <rect className="pk-edge-label-back" x={box.x} y={box.y} width={box.width} height={box.height} rx={box.height / 2} />
          <text
            className="pk-edge-label-text"
            x={box.x + box.width / 2}
            y={box.y + box.height / 2 + edgeLabelMetrics.baseline}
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

/** The note under a drawing some of whose labels had no room: how many, which their relationships' tooltips name. */
export function EdgeLabelNote({hidden}: {hidden: readonly EdgeLabel[]}) {
  const count = hidden.length
  if (!count) return null
  return (
    <div className="pk-edge-label-note" role="note" data-edge-labels-hidden={hidden.map(label => label.key).join(' ')}>
      {`${count} edge ${count === 1 ? 'label' : 'labels'} had no room: hover an edge for its kinds.`}
    </div>
  )
}
