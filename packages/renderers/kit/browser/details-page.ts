// A kit renderer that describes its selection (`MountOptions.details`), for details.spec.ts, whose page hosts it in a
// frame: it sets its own fragment, as a nested renderer does, and mounts.
import {createElement} from 'react'
import {rendererFragment} from '@githubnext/projections-renderer-sdk/protocol'
import {detailField, detailLines, sidesOf} from '../src/index.js'
import {mountRenderer, type RendererProps} from '../src/react.js'

location.hash = rendererFragment('details-page-channel-0001', 'null', 'light')

/** A rule's clauses and model, as its `data` has them. */
const clauses = (data: Record<string, unknown> | undefined) =>
  Array.isArray(data?.covers) ? data.covers.filter(item => typeof item === 'string') : undefined
const modelOf = (data: Record<string, unknown> | undefined) => (typeof data?.model === 'string' ? data.model : undefined)

function View({model, onSelect}: RendererProps) {
  return createElement(
    'ul',
    null,
    model.entities.map(row =>
      createElement(
        'li',
        {key: row.id},
        createElement('button', {type: 'button', 'data-entity-id': row.id, onClick: () => onSelect(row.id)}, row.id),
      ),
    ),
  )
}

mountRenderer(View, {
  name: 'details-page',
  capabilities: {changeHighlighting: 'supported'},
  details: row => {
    if (row.id === 'plain') return undefined
    const model = detailField(
      'Model',
      sidesOf(row, item => modelOf(item.data)),
      'code',
    )
    return [{title: 'Covers', items: detailLines(sidesOf(row, item => clauses(item.data)))}, ...(model ? [{items: [model]}] : [])]
  },
})
